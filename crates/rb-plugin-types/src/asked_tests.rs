use crate::{CheckContext, codes};

fn job(asked: Option<&str>, view: Option<&str>) -> CheckContext {
    CheckContext {
        view: view.map(|_| 1),
        url: asked.or(view).map(str::to_owned),
        rules: Vec::new(),
        args: CheckContext::args_asking("{}", asked, view),
    }
}

#[test]
fn a_run_of_the_views_own_pages_is_checked() {
    assert_eq!(
        job(None, Some("https://site.test/a")).views_page_only(),
        Ok(())
    );
    assert_eq!(job(None, None).views_page_only(), Ok(()));
}

#[test]
fn the_page_the_view_shows_is_its_own_however_it_is_written() {
    let view = Some("https://Site.TEST:443/a?x=1#top");
    for asked in [
        "https://site.test/a?x=1",
        " https://site.test:443/a?x=1#other ",
        "HTTPS://user:pw@site.test/a?x=1",
    ] {
        assert_eq!(job(Some(asked), view).asked_other_page(), None, "{asked}");
    }
    assert_eq!(
        job(Some("http://site.test"), Some("http://site.test:80/")).asked_other_page(),
        None
    );
    // A server's redirect to the path with its slash lands on the same page.
    assert_eq!(
        job(
            Some("https://site.test/docs"),
            Some("https://site.test/docs/")
        )
        .asked_other_page(),
        None
    );
    assert_eq!(
        job(
            Some("https://site.test/docs/?x=1"),
            Some("https://site.test/docs?x=1")
        )
        .asked_other_page(),
        None
    );
    assert!(
        job(
            Some("https://site.test/docs?x=2"),
            Some("https://site.test/docs?x=1")
        )
        .asked_other_page()
        .is_some(),
        "another query is another page"
    );
}

#[test]
fn a_file_page_the_view_shows_is_its_own() {
    let view = Some("file:///project/index.html");
    assert_eq!(job(view, view).asked_other_page(), None);
}

#[test]
fn another_page_is_skipped_with_the_page_named() {
    let ctx = job(
        Some("https://user:pw@site.test/b#x"),
        Some("https://site.test/a"),
    );
    assert_eq!(
        ctx.asked_other_page().as_deref(),
        Some("https://user:pw@site.test/b")
    );
    let skip = ctx.views_page_only().expect_err("another page");
    assert!(skip.skips_url(), "the runner shows it skipped, not failed");
    assert_eq!(skip.code(), Some(codes::URL_VIEW_ONLY));
    assert_eq!(
        skip.param("url"),
        Some("https://site.test/b"),
        "never the credentials"
    );
}

#[test]
fn a_page_asked_for_without_a_view_is_skipped() {
    let skip = job(Some("https://site.test/b"), None)
        .views_page_only()
        .expect_err("no view shows it");
    assert!(skip.skips_url());
}

#[test]
fn a_long_address_is_cut() {
    let long = format!("https://site.test/{}", "a".repeat(400));
    let skip = job(Some(&long), Some("https://site.test/"))
        .views_page_only()
        .expect_err("another page");
    assert_eq!(skip.param("url").map(|url| url.chars().count()), Some(200));
}
