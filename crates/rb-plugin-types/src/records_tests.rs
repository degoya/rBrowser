use super::{ASKED_URL_ARG, CheckContext};

fn context(args: &str) -> CheckContext {
    CheckContext {
        view: Some(1),
        url: Some("https://site.test/".to_owned()),
        rules: Vec::new(),
        args: args.to_owned(),
    }
}

#[test]
fn a_run_that_asked_for_a_page_says_so_in_its_arguments() {
    // RB-099-42: `url` alone is the view's page too; only the mark tells the page asked for.
    let args = CheckContext::args_asking("{}", Some("https://site.test/b.html"), None);
    assert_eq!(
        context(&args).asked_url().as_deref(),
        Some("https://site.test/b.html")
    );
    assert_eq!(context("{}").asked_url(), None, "the view's own page");
    assert_eq!(context("").asked_url(), None);
}

#[test]
fn the_mark_keeps_the_runs_arguments_and_is_only_the_hosts() {
    let args = CheckContext::args_asking(r#"{"scope":"crawl"}"#, Some("https://site.test/b"), None);
    let value: serde_json::Value = serde_json::from_str(&args).expect("json");
    assert_eq!(value["scope"], "crawl");
    assert_eq!(value[ASKED_URL_ARG], "https://site.test/b");
    // A caller's own mark never stands: the host sets it from the run's `url` alone.
    let forged = format!(r#"{{"{ASKED_URL_ARG}":"https://evil.test/"}}"#);
    assert_eq!(
        context(&CheckContext::args_asking(&forged, None, None)).asked_url(),
        None
    );
    assert_eq!(CheckContext::args_asking("", None, None), "{}");
}
