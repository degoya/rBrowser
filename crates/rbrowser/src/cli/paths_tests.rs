use super::*;

#[test]
fn paths_are_told_from_urls() {
    for path in [
        ".",
        "..\\site",
        "./app",
        "/home/u",
        "\\\\server\\share",
        "C:\\x",
        "d:/x",
        "C:",
    ] {
        assert!(looks_like_path(path), "{path}");
    }
    for url in [
        "http://localhost:5173/a",
        "localhost:5173",
        "example.com",
        "about:blank",
        "file:///C:/x.html",
    ] {
        assert!(!looks_like_path(url), "{url}");
    }
}
