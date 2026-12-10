use rb_plugin_api::test_support::MemoryHost;
use rb_plugin_api::{Capability, HttpResponse};

use super::*;

fn host() -> MemoryHost {
    let mut host = MemoryHost::new()
        .grant(Capability::Http)
        .grant(Capability::Views)
        .grant(Capability::Evaluate);
    host.responses.insert(
        "https://shop.test/".to_owned(),
        HttpResponse {
            status: 200,
            headers: vec![("content-type".to_owned(), "text/html".to_owned())],
            body: b"<html><body><h1>A</h1><h1>B</h1></body></html>".to_vec(),
        },
    );
    host
}

#[test]
fn the_check_runs_the_rules_it_is_asked_for() {
    let mut host = host();
    let ctx = CheckContext {
        view: None,
        url: Some("https://shop.test/".to_owned()),
        rules: vec!["headings.h1_multiple".to_owned()],
        args: "{}".to_owned(),
    };
    let findings = Seo.run(&mut host, &ctx).expect("run");
    let rules: Vec<&str> = findings.iter().map(|f| f.rule.as_str()).collect();
    assert_eq!(rules, ["headings.h1_multiple"]);
    assert!(host.out.is_empty(), "a check run writes no report");
    assert_eq!(Seo.describe().len(), rules::RULES.len());
}

#[test]
fn the_command_and_the_tool_are_one_and_others_are_unknown() {
    let mut host = host();
    let answer = Seo
        .run_command(&mut host, "check", r#"{"url": "https://shop.test/"}"#)
        .expect("command");
    assert!(answer.contains("\"pages\":1"));
    let failure = Seo.call_tool(&mut host, "nope", "{}").expect_err("unknown");
    assert_eq!(failure.code(), Some(codes::UNKNOWN_CONTRIBUTION));
    let failure = Seo
        .run_command(&mut host, "@page", "{}")
        .expect_err("no page script");
    assert_eq!(failure.code(), Some(codes::UNKNOWN_CONTRIBUTION));
}

#[test]
fn the_hreflang_and_parity_commands_run_the_check_with_their_argument() {
    let mut host = host();
    let answer = Seo
        .run_command(&mut host, "hreflang", r#"{"url": "https://shop.test/"}"#)
        .expect("command");
    assert!(answer.contains("\"scope\":\"hreflang\""), "{answer}");
    let answer = Seo
        .run_command(&mut host, "parity", r#"{"url": "https://shop.test/"}"#)
        .expect("command");
    assert!(answer.contains("\"scope\":\"page\""), "{answer}");
    let ctx = CheckContext {
        view: None,
        url: Some("https://shop.test/".to_owned()),
        rules: Vec::new(),
        args: r#"{"scope": "hreflang"}"#.to_owned(),
    };
    let findings = Seo.run(&mut host, &ctx).expect("run");
    assert!(findings.iter().all(|f| f.rule.starts_with("hreflang.")));
}

/// A page with a product missing its offers (a property its rich result needs), a JSON-LD block
/// that is no JSON and two `h1`, checked for exactly those rules.
fn schema_findings(structured_data: Option<&str>) -> Vec<String> {
    let mut host = host();
    let body = r#"<html><head><script type="application/ld+json">{</script></head><body>
<h1>A</h1><h1>B</h1>
<div itemscope itemtype="https://schema.org/Product"><span itemprop="sku">1</span></div>
</body></html>"#;
    host.responses
        .get_mut("https://shop.test/")
        .expect("served")
        .body = body.as_bytes().to_vec();
    if let Some(active) = structured_data {
        host.settings.insert(
            "plugins.active.structured-data".to_owned(),
            active.to_owned(),
        );
    }
    let ctx = CheckContext {
        view: None,
        url: Some("https://shop.test/".to_owned()),
        rules: vec![
            "microdata.required_missing".to_owned(),
            "structured.jsonld_invalid".to_owned(),
            "headings.h1_multiple".to_owned(),
        ],
        args: "{}".to_owned(),
    };
    let mut rules: Vec<String> = Seo
        .run(&mut host, &ctx)
        .expect("run")
        .into_iter()
        .map(|finding| finding.rule)
        .collect();
    rules.sort();
    rules.dedup();
    rules
}

#[test]
fn the_schema_org_findings_are_left_to_structured_data_while_it_is_active() {
    // RB-100-46: `structured-data` is the source of these findings; the SEO check stays silent.
    assert_eq!(schema_findings(Some("true")), ["headings.h1_multiple"]);
}

#[test]
fn the_schema_org_findings_are_reported_while_structured_data_is_not_active() {
    for answer in [None, Some("false")] {
        let rules = schema_findings(answer);
        for rule in [
            "microdata.required_missing",
            "structured.jsonld_invalid",
            "headings.h1_multiple",
        ] {
            assert!(rules.iter().any(|found| found == rule), "{rule}: {rules:?}");
        }
    }
}
