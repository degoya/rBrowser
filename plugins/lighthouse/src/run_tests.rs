use rb_plugin_api::{CheckContext, Failure, FailureKind, codes};
use serde_json::{Value, json};

use super::*;
use crate::fake::{FakeHost, NOW, Outcome};

fn two_breakpoints() -> FakeHost {
    let mut host = FakeHost::with_views(&[(1, "mobile", 375), (2, "desktop", 1440)]);
    let mut firefox = host.views[1].clone();
    firefox.id = 3;
    firefox.breakpoint = "firefox".to_owned();
    firefox.engine = "firefox".to_owned();
    host.views.push(firefox);
    host.done().done()
}

fn written_json(host: &FakeHost, path: &str) -> Value {
    serde_json::from_slice(&host.written[path]).expect("written JSON")
}

#[test]
fn run_ids_are_utc_timestamps() {
    assert_eq!(run_id(NOW), "20261112-100000");
    assert_eq!(run_id(0), "19700101-000000");
    assert_eq!(run_id(951_782_400 + 3_661), "20000229-010101");
}

#[test]
fn measures_each_breakpoint_saves_both_reports_and_a_summary() {
    let mut host = two_breakpoints();
    let summary = run(&mut host, &Request::default()).expect("runs");
    let id = "20261112-100000";
    for name in ["mobile", "desktop"] {
        assert!(host.written.contains_key(&format!("{id}/{name}.html")));
        assert!(host.written.contains_key(&format!("{id}/{name}.json")));
    }
    assert_eq!(written_json(&host, &format!("{id}/run.json")), summary);
    assert_eq!(written_json(&host, LATEST), summary);
    let mobile = &summary["breakpoints"][0];
    assert_eq!(mobile["breakpoint"], "mobile");
    assert_eq!(mobile["width"], 375);
    assert_eq!(mobile["formFactor"], "mobile");
    assert_eq!(mobile["scores"]["accessibility"], 62);
    assert_eq!(
        mobile["report"],
        ".rbrowser/out/lighthouse/20261112-100000/mobile.html"
    );
    assert_eq!(summary["breakpoints"][1]["formFactor"], "desktop");
    assert_eq!(summary["skipped"][0]["breakpoint"], "firefox");
    assert_eq!(summary["skipped"][0]["reason"], "engine");
    assert_eq!(summary["categories"].as_array().map(Vec::len), Some(4));
    assert_eq!(summary["cancelled"], false);
    assert_eq!(host.progress, [(1, 2), (2, 2)]);
    // One at a time: the second start comes after the first job's release.
    let methods = host.methods();
    let second_start = methods
        .iter()
        .rposition(|method| *method == "lighthouse.start")
        .expect("two starts");
    let first_release = methods
        .iter()
        .position(|method| *method == "lighthouse.release")
        .expect("a release");
    assert!(first_release < second_start);
}

#[test]
fn each_job_gets_its_breakpoints_emulation_and_the_project_categories() {
    let config = r#"{ "checks": { "lighthouse": { "categories": ["performance"] } } }"#;
    let mut host = two_breakpoints()
        .with_file(".rbrowser/config.json", config)
        .set("throttling", "\"devtools\"");
    let summary = run(&mut host, &Request::default()).expect("runs");
    assert_eq!(summary["categories"], json!(["performance"]));
    let starts: Vec<&Value> = host
        .calls
        .iter()
        .filter(|(method, _)| method == "lighthouse.start")
        .map(|(_, params)| params)
        .collect();
    assert_eq!(starts[0]["settings"]["screenEmulation"]["width"], 375);
    assert_eq!(starts[0]["settings"]["formFactor"], "mobile");
    assert_eq!(starts[1]["settings"]["screenEmulation"]["width"], 1440);
    assert_eq!(
        starts[1]["settings"]["onlyCategories"],
        json!(["performance"])
    );
    assert_eq!(starts[1]["settings"]["throttlingMethod"], "devtools");
    assert_eq!(starts[1]["url"], "http://localhost:5173/");
}

#[test]
fn the_command_reports_the_findings_with_their_breakpoints_views() {
    let mut host = two_breakpoints();
    let request = Request {
        report: true,
        ..Request::default()
    };
    let summary = run(&mut host, &request).expect("runs");
    assert_eq!(
        summary["findings"].as_u64(),
        Some(host.reported.len() as u64)
    );
    let image_alt: Vec<_> = host
        .reported
        .iter()
        .filter(|finding| finding.rule == "image-alt")
        .collect();
    assert_eq!(
        image_alt.iter().map(|f| f.view).collect::<Vec<_>>(),
        [Some(1), Some(2)]
    );
    let mut quiet = two_breakpoints();
    run(&mut quiet, &Request::default()).expect("runs");
    assert!(quiet.reported.is_empty(), "the MCP tool only answers");
}

#[test]
fn a_breakpoint_that_fails_is_listed_and_the_run_goes_on() {
    let mut host = FakeHost::with_views(&[(1, "mobile", 375), (2, "desktop", 1440)])
        .then(Outcome::Failed {
            code: -32014,
            message: "net::ERR_CONNECTION_REFUSED".to_owned(),
        })
        .done();
    let summary = run(&mut host, &Request::default()).expect("runs");
    assert_eq!(summary["failures"][0]["breakpoint"], "mobile");
    assert_eq!(
        summary["failures"][0]["reason"],
        "net::ERR_CONNECTION_REFUSED"
    );
    assert_eq!(summary["breakpoints"][0]["breakpoint"], "desktop");
}

#[test]
fn a_cancelled_job_ends_the_run() {
    let mut host = FakeHost::with_views(&[(1, "mobile", 375), (2, "desktop", 1440)])
        .done()
        .then(Outcome::Cancelled);
    let summary = run(&mut host, &Request::default()).expect("runs");
    assert_eq!(summary["cancelled"], true);
    assert_eq!(summary["breakpoints"].as_array().map(Vec::len), Some(1));
}

#[test]
fn without_a_sidecar_the_run_fails_with_the_plugins_message() {
    let mut host = two_breakpoints();
    host.sidecar_failure = Some(Failure::coded(
        FailureKind::NotSupported,
        codes::NOT_AVAILABLE,
    ));
    let failure = run(&mut host, &Request::default()).expect_err("no sidecar");
    assert_eq!(failure.code(), Some("plugin.lighthouse.errors.no_sidecar"));
    assert!(host.written.is_empty());
}

#[test]
fn only_firefox_views_is_no_run() {
    let mut host = FakeHost::with_views(&[(1, "firefox", 1440)]);
    host.views[0].engine = "firefox".to_owned();
    let failure = run(&mut host, &Request::default()).expect_err("nothing to run");
    assert_eq!(failure.code(), Some("plugin.lighthouse.errors.no_targets"));
}

#[test]
fn the_summary_keeps_the_previous_runs_scores() {
    let mut host = two_breakpoints();
    run(&mut host, &Request::default()).expect("first run");
    host.now = NOW + 3600;
    host.outcomes = two_breakpoints().outcomes;
    let second = run(&mut host, &Request::default()).expect("second run");
    assert_eq!(second["runId"], "20261112-110000");
    assert_eq!(second["previous"]["runId"], "20261112-100000");
    assert_eq!(
        second["previous"]["breakpoints"][0]["scores"]["accessibility"],
        62
    );
}

#[test]
fn a_check_run_measures_the_contexts_view_with_the_rules_switched_on() {
    let mut host = two_breakpoints();
    let ctx = CheckContext {
        view: Some(2),
        url: None,
        rules: vec!["image-alt".to_owned(), "charset".to_owned()],
        args: String::new(),
    };
    let findings = check(&mut host, &ctx).expect("checks");
    let mut rules: Vec<&str> = findings.iter().map(|f| f.rule.as_str()).collect();
    rules.sort_unstable();
    assert_eq!(rules, ["charset", "image-alt"]);
    assert!(findings.iter().all(|f| f.view == Some(2)));
    assert!(host.reported.is_empty(), "the checks report the findings");
    let firefox = CheckContext {
        view: Some(3),
        ..ctx
    };
    // Skipped for its engine, not "nothing found" (RB-080-98).
    let failure = check(&mut host, &firefox).expect_err("skipped");
    assert_eq!(failure.unserved_engine_in(3), Some("firefox"));
}

fn check_of(view: u32) -> CheckContext {
    CheckContext {
        view: Some(view),
        url: None,
        rules: vec!["image-alt".to_owned(), "charset".to_owned()],
        args: String::new(),
    }
}

#[test]
fn a_check_run_saves_its_measurement_as_a_run_of_its_view() {
    // RB-100-10: the bar under the views and the history read saved runs only.
    let mut host = two_breakpoints();
    let findings = check(&mut host, &check_of(2)).expect("checks");
    let id = "20261112-100000-v2";
    assert_eq!(check_run_id(NOW, Some(2)), id);
    assert_eq!(check_run_id(NOW, None), "20261112-100000");
    assert!(host.written.contains_key(&format!("{id}/desktop.html")));
    assert!(host.written.contains_key(&format!("{id}/desktop.json")));
    let summary = written_json(&host, &format!("{id}/run.json"));
    // A checks run measures each view on its own and at once: `latest.json` and the comparison
    // with the run before stay the command's (review of wave 100-w2).
    assert!(!host.written.contains_key(LATEST));
    assert!(summary["previous"].is_null());
    assert_eq!(summary["runId"], id);
    assert_eq!(summary["version"], SUMMARY_VERSION);
    assert_eq!(summary["breakpoints"].as_array().map(Vec::len), Some(1));
    let desktop = &summary["breakpoints"][0];
    assert_eq!(desktop["breakpoint"], "desktop");
    assert_eq!(desktop["view"], 2);
    assert_eq!(desktop["scores"]["accessibility"], 62);
    assert_eq!(
        desktop["report"],
        ".rbrowser/out/lighthouse/20261112-100000-v2/desktop.html"
    );
    assert_eq!(summary["findings"].as_u64(), Some(findings.len() as u64));
    assert!(host.reported.is_empty(), "the checks report the findings");
    assert!(
        host.progress.is_empty(),
        "the checks show their own progress"
    );
    let runs = crate::history::list(&mut host);
    assert_eq!(runs[0].id, id);
    assert_eq!(runs[0].breakpoints[0].report, format!("{id}/desktop.html"));
}

#[test]
fn check_runs_of_views_started_in_the_same_second_keep_their_own_runs() {
    // The checks run a job per view, several at once (`checks.parallel`).
    let mut host = two_breakpoints();
    check(&mut host, &check_of(1)).expect("view 1");
    host.now = NOW;
    check(&mut host, &check_of(2)).expect("view 2");
    let mobile = written_json(&host, "20261112-100000-v1/run.json");
    let desktop = written_json(&host, "20261112-100000-v2/run.json");
    assert_eq!(mobile["breakpoints"][0]["breakpoint"], "mobile");
    assert_eq!(desktop["breakpoints"][0]["breakpoint"], "desktop");
    assert!(
        desktop["previous"].is_null(),
        "no comparison with another view's run"
    );
    let ids: Vec<String> = crate::history::list(&mut host)
        .into_iter()
        .map(|run| run.id)
        .collect();
    assert_eq!(ids, ["20261112-100000-v2", "20261112-100000-v1"]);
}

#[test]
fn a_check_over_several_breakpoints_keeps_the_findings_of_the_pages_that_loaded() {
    // Without a view the check measures every breakpoint; one page that does not load fails
    // the check only when no other was measured (review of wave 100-w2).
    let mut host = FakeHost::with_views(&[(1, "mobile", 375), (2, "desktop", 1440)])
        .not_loaded(
            "FAILED_DOCUMENT_REQUEST",
            "Lighthouse was unable to reliably load the page you requested. \
             (Details: net::ERR_CONNECTION_REFUSED)",
        )
        .done();
    let all = CheckContext {
        view: None,
        ..check_of(1)
    };
    let findings = check(&mut host, &all).expect("desktop was measured");
    assert!(!findings.is_empty());
    assert!(
        findings.iter().all(|finding| finding.view == Some(2)),
        "a page that did not load has no findings"
    );
    assert!(
        host.logs
            .iter()
            .any(|(level, line)| level == "warn" && line.contains("page_not_loaded"))
    );
}

#[test]
fn a_check_run_without_a_page_to_measure_saves_nothing() {
    let mut host = FakeHost::with_views(&[(1, "mobile", 375)]);
    host.views[0].url = "about:blank".to_owned();
    let findings = check(&mut host, &check_of(1)).expect("nothing to check");
    assert!(findings.is_empty());
    assert!(host.written.is_empty());
}

#[test]
fn a_check_run_whose_page_does_not_load_fails_with_the_reason_and_keeps_the_run() {
    let mut host = FakeHost::with_views(&[(1, "mobile", 375)]).not_loaded(
        "FAILED_DOCUMENT_REQUEST",
        "Lighthouse was unable to reliably load the page you requested. \
         (Details: net::ERR_CONNECTION_REFUSED)",
    );
    let failure = check(&mut host, &check_of(1)).expect_err("not 0 findings");
    assert_eq!(
        failure.code(),
        Some("plugin.lighthouse.errors.page_not_loaded")
    );
    assert_eq!(failure.param("code"), Some("FAILED_DOCUMENT_REQUEST"));
    assert_eq!(failure.param("reason"), Some("net::ERR_CONNECTION_REFUSED"));
    let summary = written_json(&host, "20261112-100000-v1/run.json");
    let entry = &summary["breakpoints"][0];
    assert_eq!(entry["runtimeError"], "FAILED_DOCUMENT_REQUEST");
    assert_eq!(entry["scores"]["performance"], Value::Null);
}

#[test]
fn a_check_run_behind_a_sign_in_says_so() {
    let mut host = FakeHost::with_views(&[(1, "mobile", 375)])
        .not_loaded(
            "FAILED_DOCUMENT_REQUEST",
            "Lighthouse was unable to reliably load the page you requested. \
             (Details: net::ERR_INVALID_AUTH_CREDENTIALS)",
        )
        .not_loaded(
            "ERRORED_DOCUMENT_REQUEST",
            "Lighthouse was unable to reliably load the page you requested. (Status code: 401)",
        );
    let failure = check(&mut host, &check_of(1)).expect_err("a sign-in");
    assert_eq!(
        failure.code(),
        Some("plugin.lighthouse.errors.sign_in_required")
    );
    assert_eq!(failure.kind, FailureKind::AccessDenied);
    assert_eq!(
        failure.param("reason"),
        Some("net::ERR_INVALID_AUTH_CREDENTIALS")
    );
    host.now = NOW + 60;
    let failure = check(&mut host, &check_of(1)).expect_err("a 401");
    assert_eq!(
        failure.code(),
        Some("plugin.lighthouse.errors.sign_in_required")
    );
    assert_eq!(failure.param("reason"), Some("HTTP 401"));
    assert_eq!(failure.param("code"), Some("ERRORED_DOCUMENT_REQUEST"));
}

#[test]
fn the_command_keeps_a_page_that_did_not_load_as_a_measured_breakpoint() {
    let mut host = FakeHost::with_views(&[(1, "mobile", 375)]).not_loaded(
        "ERRORED_DOCUMENT_REQUEST",
        "Lighthouse was unable to reliably load the page you requested. (Status code: 500)",
    );
    let summary = run(&mut host, &Request::default()).expect("the run goes on");
    assert_eq!(
        summary["breakpoints"][0]["runtimeError"],
        "ERRORED_DOCUMENT_REQUEST"
    );
    assert_eq!(summary["failures"], json!([]));
}

#[test]
fn a_breakpoint_without_a_pixel_ratio_is_saved_at_one() {
    let mut host = two_breakpoints();
    host.views[1].dpr = 0.0;
    let summary = run(&mut host, &Request::default()).expect("runs");
    assert_eq!(summary["breakpoints"][1]["dpr"], 1.0);
    let starts: Vec<&Value> = host
        .calls
        .iter()
        .filter(|(method, _)| method == "lighthouse.start")
        .map(|(_, params)| params)
        .collect();
    assert_eq!(
        starts[1]["settings"]["screenEmulation"]["deviceScaleFactor"],
        1.0
    );
}
