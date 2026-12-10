use super::{
    authority_of, host_of, is_web_url, origin_of, percent_decode, percent_decode_tolerant,
    percent_encode,
};

#[test]
fn the_authority_keeps_the_port_and_drops_the_user_info() {
    assert_eq!(
        authority_of("https://WWW.Example.test:8080/a?b"),
        Some("WWW.Example.test:8080")
    );
    assert_eq!(authority_of("http://user:pw@a.test#x"), Some("a.test"));
    assert_eq!(authority_of("http://[::1]:8080/"), Some("[::1]:8080"));
    assert_eq!(authority_of("ftp://x/y"), Some("x"));
    assert_eq!(authority_of("about:blank"), None);
    assert_eq!(authority_of("https://"), None);
    assert_eq!(authority_of("https:///nohost"), None);
}

#[test]
fn a_web_url_is_http_or_https_with_a_host() {
    for url in [
        "https://example.com",
        "http://localhost:3000/x",
        "HTTPS://Example.com/a?b#c",
        "http://user@a.test/",
        "http://[::1]:8080/",
    ] {
        assert!(is_web_url(url), "{url}");
    }
}

#[test]
fn a_url_without_host_or_of_another_scheme_is_no_web_url() {
    for url in [
        "http://",
        "https://",
        "https:///nohost",
        "http://user@/x",
        "http://:8080/",
        "about:blank",
        "file:///C:/x.html",
        "data:text/html,x",
        "ws://live.test",
        "example.com",
        "",
    ] {
        assert!(!is_web_url(url), "{url}");
    }
}

#[test]
fn a_web_url_holds_no_whitespace_or_control_character() {
    for url in [
        " https://example.com",
        "https://example.com ",
        "https://exa mple.com/",
        "https://example.com/a b",
        "https://example.com/\n",
        "https://example.com/\u{7f}",
    ] {
        assert!(!is_web_url(url), "{url:?}");
    }
}

#[test]
fn the_host_leaves_scheme_port_and_user_out() {
    assert_eq!(
        host_of("https://u:p@Fonts.Example.com:8443/a.woff2").as_deref(),
        Some("fonts.example.com")
    );
    assert_eq!(
        host_of("http://127.0.0.1:18766/account").as_deref(),
        Some("127.0.0.1")
    );
    assert_eq!(
        host_of("https://User@WWW.a.test:8080/x").as_deref(),
        Some("www.a.test")
    );
    assert_eq!(host_of("http://[::1]:8080/x").as_deref(), Some("[::1]"));
    assert_eq!(
        host_of("wss://Live.test/socket").as_deref(),
        Some("live.test")
    );
}

#[test]
fn no_host_outside_the_web_schemes_or_without_one() {
    for url in [
        "about:blank",
        "file:///C:/site/index.html",
        "data:font/woff2;base64,AA",
        "ftp://x/y",
        "http://",
        "http://user@/x",
        "",
    ] {
        assert_eq!(host_of(url), None, "{url}");
    }
}

#[test]
fn the_origin_drops_path_user_info_and_the_default_port() {
    assert_eq!(
        origin_of("http://127.0.0.1:18767/storage/index.html?x#y").as_deref(),
        Some("http://127.0.0.1:18767")
    );
    assert_eq!(
        origin_of("HTTPS://User:pw@Example.COM:443/a").as_deref(),
        Some("https://example.com")
    );
    assert_eq!(
        origin_of("HTTP://Example.com:80/a?b#c").as_deref(),
        Some("http://example.com")
    );
    assert_eq!(
        origin_of("https://Shop.Example.com:8443/cart?x=1#top").as_deref(),
        Some("https://shop.example.com:8443")
    );
    assert_eq!(
        origin_of("http://localhost:3000").as_deref(),
        Some("http://localhost:3000")
    );
    assert_eq!(
        origin_of("https://a.test?x").as_deref(),
        Some("https://a.test")
    );
    assert_eq!(
        origin_of("http://[::1]:8080/").as_deref(),
        Some("http://[::1]:8080")
    );
}

#[test]
fn no_origin_for_other_schemes_or_broken_urls() {
    for url in [
        "about:blank#rb-view-1",
        "rbrowser://ui/index.html",
        "devtools://devtools/x",
        "file:///C:/x.html",
        "data:text/html,hi",
        "wss://live.test",
        "ftp://a.b",
        "http://",
        "https:///nohost",
        "",
    ] {
        assert_eq!(origin_of(url), None, "{url}");
    }
}

#[test]
fn an_origin_is_its_own_origin() {
    for origin in [
        "https://example.com",
        "http://localhost:3000",
        "http://[::1]:8080",
    ] {
        assert_eq!(origin_of(origin).as_deref(), Some(origin));
    }
}

#[test]
fn the_user_info_is_dropped_from_the_address() {
    use super::without_user_info;
    assert_eq!(
        without_user_info("https://user:pw@a.test:8080/p?q=1#f"),
        "https://a.test:8080/p?q=1#f"
    );
    // Only the authority's: an `@` in the path, the query or the fragment stays.
    assert_eq!(
        without_user_info("https://a.test/@me?mail=a@b#c@d"),
        "https://a.test/@me?mail=a@b#c@d"
    );
    assert_eq!(without_user_info("mailto:a@b.test"), "mailto:a@b.test");
    assert_eq!(without_user_info("https://a.test/"), "https://a.test/");
}

#[test]
fn the_user_info_is_found_where_a_browser_finds_it() {
    use super::without_user_info;
    // A browser skips every `/` and `\` after a web scheme's `:` and ends the authority at a
    // `\` too, so `http:///user:pw@host/` signs in as `user` - its user info goes as well.
    for (url, clean) in [
        ("http:///user:pw@a.test/", "http:///a.test/"),
        ("https:////user:pw@a.test/p", "https:////a.test/p"),
        ("http://\\user:pw@a.test/", "http://\\a.test/"),
        ("https://a.test\\@evil/", "https://a.test\\@evil/"),
    ] {
        assert_eq!(without_user_info(url), clean, "{url}");
    }
}

#[test]
fn the_strict_decode_reads_every_escape() {
    assert_eq!(percent_decode("/a%20b/c").as_deref(), Some("/a b/c"));
    assert_eq!(percent_decode("%2F%2f%5C%00").as_deref(), Some("//\\\0"));
    assert_eq!(
        percent_decode("%C3%A9t%c3%a9").as_deref(),
        Some("\u{e9}t\u{e9}")
    );
    assert_eq!(percent_decode("%2525").as_deref(), Some("%25"));
    assert_eq!(percent_decode("plain+text").as_deref(), Some("plain+text"));
    assert_eq!(percent_decode("").as_deref(), Some(""));
}

#[test]
fn the_strict_decode_refuses_a_broken_escape_or_no_utf8() {
    for text in [
        "%", "%2", "a%", "%zz", "%2g", "%+1", "%-1", "% 1", "%%41", "%\u{e9}1", "%C3", "%FF",
    ] {
        assert_eq!(percent_decode(text), None, "{text:?}");
    }
}

#[test]
fn the_tolerant_decode_keeps_a_broken_escape_as_written() {
    assert_eq!(percent_decode_tolerant("/a%20b"), b"/a b");
    assert_eq!(percent_decode_tolerant("%2F%5c%00"), b"/\\\0");
    assert_eq!(percent_decode_tolerant("%"), b"%");
    assert_eq!(percent_decode_tolerant("a%2"), b"a%2");
    assert_eq!(percent_decode_tolerant("%zz%41"), b"%zzA");
    assert_eq!(percent_decode_tolerant("%+1"), b"%+1");
    assert_eq!(percent_decode_tolerant("%%41"), b"%A");
    assert_eq!(percent_decode_tolerant("%FF"), [0xFF]);
    assert_eq!(percent_decode_tolerant("\u{e9}%41"), "\u{e9}A".as_bytes());
}

#[test]
fn the_encode_keeps_only_the_unreserved_bytes() {
    assert_eq!(percent_encode("aZ09-._~"), "aZ09-._~");
    assert_eq!(
        percent_encode("C:\\a b#?&+/"),
        "C%3A%5Ca%20b%23%3F%26%2B%2F"
    );
    assert_eq!(percent_encode("\u{e9}"), "%C3%A9");
    for text in ["/x y/%", "C:\\Users\\\u{e9}t\u{e9}\\a&b=c", ""] {
        assert_eq!(percent_decode(&percent_encode(text)).as_deref(), Some(text));
    }
}
