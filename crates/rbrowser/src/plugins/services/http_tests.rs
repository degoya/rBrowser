use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, RwLock};

use rb_plugin_types::{HttpRequest, codes};
use ureq::http::Uri;

use super::{
    Agents, RESPONSE_HEADERS, admitted, admitted_loopback, agents, fetch_blocking, needs_loopback,
    passed_value,
};
use crate::basic_auth::fetch::Authorization;
use crate::basic_auth::origin::AuthOrigin;
use crate::basic_auth::store::Credential;
use crate::plugins::services::net::Origin;

fn addresses(list: &[&str]) -> Vec<SocketAddr> {
    list.iter()
        .map(|text| text.parse().expect("an address"))
        .collect()
}

fn uri(text: &str) -> Uri {
    text.parse().expect("a URI")
}

#[test]
fn a_name_outside_the_project_reaches_only_its_public_addresses() {
    let mixed = addresses(&["10.0.0.5:443", "93.184.216.34:443", "[::1]:443"]);
    let kept = admitted(&uri("https://site.test/"), &mixed, &[]).expect("one public");
    assert_eq!(&kept[..], &addresses(&["93.184.216.34:443"])[..]);

    let internal = addresses(&["127.0.0.1:80", "169.254.169.254:80"]);
    let refused = admitted(&uri("http://metadata.test/"), &internal, &[]).expect_err("none");
    assert!(matches!(refused, ureq::Error::Other(_)));
}

#[test]
fn the_projects_own_origin_may_be_local() {
    let local = vec![Origin::of("http://localhost:3000/").expect("origin")];
    let loopback = addresses(&["127.0.0.1:3000", "[::1]:3000"]);
    let kept = admitted(&uri("http://localhost:3000/robots.txt"), &loopback, &local)
        .expect("the project's own");
    assert_eq!(kept.len(), 2);
    // Another port of the same host is another origin.
    let other = addresses(&["127.0.0.1:5432"]);
    assert!(admitted(&uri("http://localhost:5432/"), &other, &local).is_err());
}

#[test]
fn a_refused_address_is_the_url_denied_code_and_nothing_connects() {
    let agent = agents(std::sync::Arc::default());
    let refused = fetch_blocking(
        &agent,
        &HttpRequest {
            method: "GET".to_owned(),
            url: "http://127.0.0.1:9/".to_owned(),
            ..HttpRequest::default()
        },
        1024,
        None,
    )
    .expect_err("loopback");
    assert_eq!(refused.code(), Some(codes::HTTP_URL_DENIED));
}

#[test]
fn the_security_headers_reach_the_plugins_and_never_a_cookie_value() {
    for name in [
        "content-security-policy",
        "strict-transport-security",
        "x-frame-options",
        "x-content-type-options",
        "referrer-policy",
        "permissions-policy",
        "access-control-allow-origin",
        "access-control-allow-credentials",
        "date",
        "set-cookie",
        "www-authenticate",
        "proxy-authenticate",
    ] {
        assert!(RESPONSE_HEADERS.contains(&name), "{name}");
    }
    assert!(!RESPONSE_HEADERS.contains(&"cookie"));
    assert_eq!(
        passed_value(
            "set-cookie",
            "sid=SECRET123; Path=/; Secure; HttpOnly; SameSite=Lax"
        ),
        "sid=; Path=/; Secure; HttpOnly; SameSite=Lax"
    );
    assert_eq!(passed_value("set-cookie", "token=a=b=c"), "token=");
    assert_eq!(passed_value("set-cookie", "SECRETONLY"), "");
    assert_eq!(
        passed_value("content-security-policy", "default-src 'self'"),
        "default-src 'self'"
    );
}

#[test]
fn a_set_cookie_passes_only_its_name_and_known_attributes() {
    // A folded second cookie, a quoted value with `;` and an unknown token leak nothing.
    assert_eq!(
        passed_value("set-cookie", "a=1; Path=/, b=SECRET; Secure"),
        "a=; Secure"
    );
    assert_eq!(
        passed_value("set-cookie", "sid=\"x;SECRET\"; HttpOnly"),
        "sid=; HttpOnly"
    );
    assert_eq!(
        passed_value(
            "set-cookie",
            "id=1; Expires=Thu, 01 Jan 2030 00:00:00 GMT; Max-Age=3600; Domain=example.test; SameSite=Lax; Partitioned; X-Secret=abc"
        ),
        "id=; Expires=Thu, 01 Jan 2030 00:00:00 GMT; Max-Age=3600; Domain=example.test; SameSite=Lax; Partitioned"
    );
    assert_eq!(
        passed_value(
            "set-cookie",
            "id=1; Expires=Thu, 01 Jan 2030 00:00:00 GMT, b=SECRET"
        ),
        "id="
    );
}

/// A server on 127.0.0.1 that answers each connection with `answer` and hands the request it
/// read back, and an agent that admits it as the project's own origin.
fn server(answer: &'static str) -> (String, Agents, std::sync::mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let origin = format!("http://{}", listener.local_addr().expect("address"));
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut request = Vec::new();
            let mut chunk = [0u8; 1024];
            while !request.windows(4).any(|end| end == b"\r\n\r\n") {
                match stream.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(read) => request.extend_from_slice(&chunk[..read]),
                }
            }
            let _ = sender.send(String::from_utf8_lossy(&request).into_owned());
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    let local = vec![Origin::of(&format!("{origin}/")).expect("origin")];
    (origin, agents(Arc::new(RwLock::new(local))), receiver)
}

fn get(url: &str, headers: &[(&str, &str)]) -> HttpRequest {
    HttpRequest {
        method: "GET".to_owned(),
        url: url.to_owned(),
        headers: headers
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        body: Vec::new(),
    }
}

/// The redirect leads to a port nothing listens on, outside the project's origins: followed, the
/// fetch would fail, so an answer with the 301 itself is the proof - no timing involved.
#[test]
fn a_redirect_is_answered_not_followed() {
    let (origin, agent, _requests) = server(
        "HTTP/1.1 301 Moved\r\nLocation: http://127.0.0.1:9/elsewhere\r\nContent-Length: 0\r\n\r\n",
    );
    let answer = fetch_blocking(
        &agent,
        &get(&format!("{origin}/sitemap.xml"), &[]),
        1024,
        None,
    )
    .expect("answers");
    assert_eq!(answer.status, 301);
    assert!(answer.headers.contains(&(
        "location".to_owned(),
        "http://127.0.0.1:9/elsewhere".to_owned()
    )));
}

#[test]
fn only_the_allowed_headers_go_out_and_the_body_is_capped() {
    let (origin, agent, requests) = server("HTTP/1.1 200 OK\r\nContent-Length: 2000\r\n\r\n");
    let request = get(
        &format!("{origin}/big"),
        &[
            ("Accept", "application/xml"),
            ("Cookie", "secret=1"),
            ("Authorization", "Bearer x"),
        ],
    );
    let failure = fetch_blocking(&agent, &request, 100, None).expect_err("too large");
    assert_eq!(failure.code(), Some(codes::TOO_LARGE));
    let sent = requests.recv().expect("a request").to_ascii_lowercase();
    assert!(sent.contains("accept: application/xml"));
    assert!(!sent.contains("cookie"));
    assert!(!sent.contains("authorization"));
}

#[test]
fn other_methods_are_refused() {
    let mut request = get("http://127.0.0.1:9/", &[]);
    request.method = "POST".to_owned();
    let failure =
        fetch_blocking(&agents(Arc::default()), &request, 100, None).expect_err("refused");
    assert_eq!(failure.code(), Some(codes::HTTP_FAILED));
}

/// No cookie store: ureq's `cookies` feature is not enabled in the workspace.
#[test]
fn a_cookie_the_server_sets_never_goes_back() {
    let (origin, agent, requests) =
        server("HTTP/1.1 200 OK\r\nSet-Cookie: session=abc; Path=/\r\nContent-Length: 0\r\n\r\n");
    for path in ["robots.txt", "sitemap.xml"] {
        fetch_blocking(&agent, &get(&format!("{origin}/{path}"), &[]), 1024, None)
            .expect("answers");
    }
    let first = requests.recv().expect("a request").to_ascii_lowercase();
    let second = requests.recv().expect("a request").to_ascii_lowercase();
    assert!(second.contains("get /sitemap.xml"), "{second}");
    for sent in [first, second] {
        assert!(!sent.contains("cookie"), "{sent}");
    }
}

const SECRET: &str = "transport-test-password-1";

fn signed_for(origin: &str) -> Authorization {
    let credential = Credential::new("ada", SECRET).expect("valid");
    Authorization::basic(AuthOrigin::parse(origin).expect("origin"), &credential)
}

/// RB-099-30: the host's credential goes to the origin it was made for, a plugin's own
/// `Authorization` never, and the answer shows the plugin no request header.
#[test]
fn the_stored_credential_goes_out_only_to_its_own_origin() {
    let (origin, agent, requests) = server(
        "HTTP/1.1 200 OK\r\nContent-Security-Policy: default-src 'self'\r\nContent-Length: 0\r\n\r\n",
    );
    let signed = signed_for(&format!("{origin}/"));
    let request = get(&format!("{origin}/"), &[("Authorization", "Bearer plugin")]);
    let answer = fetch_blocking(&agent, &request, 1024, Some(&signed)).expect("answers");
    assert_eq!(answer.status, 200);
    assert!(
        answer
            .headers
            .iter()
            .all(|(name, value)| name != "authorization" && !value.contains("Basic"))
    );
    let sent = requests.recv().expect("a request");
    let lower = sent.to_ascii_lowercase();
    assert!(
        lower.contains("authorization: basic ywrhonryyw5zcg9ydc10zxn0lxbhc3n3b3jklte="),
        "{sent}"
    );
    assert!(!lower.contains("bearer plugin"), "{sent}");
    assert_eq!(lower.matches("authorization:").count(), 1, "{sent}");

    // Made for another port of the same host: nothing goes out.
    let elsewhere = signed_for("http://127.0.0.1:9/");
    fetch_blocking(
        &agent,
        &get(&format!("{origin}/a"), &[]),
        1024,
        Some(&elsewhere),
    )
    .expect("answers");
    let sent = requests.recv().expect("a request").to_ascii_lowercase();
    assert!(!sent.contains("authorization"), "{sent}");

    // Without a stored credential: nothing either.
    fetch_blocking(&agent, &get(&format!("{origin}/b"), &[]), 1024, None).expect("answers");
    let sent = requests.recv().expect("a request").to_ascii_lowercase();
    assert!(!sent.contains("authorization"), "{sent}");
}

/// An answer that asks for a sign-in reaches the plugin with its challenge, so it can say so.
#[test]
fn a_sign_in_challenge_reaches_the_plugin() {
    let (origin, agent, _requests) = server(
        "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"Staging\"\r\nContent-Length: 0\r\n\r\n",
    );
    let answer =
        fetch_blocking(&agent, &get(&format!("{origin}/"), &[]), 1024, None).expect("answers");
    assert_eq!(answer.status, 401);
    assert!(answer.headers.contains(&(
        "www-authenticate".to_owned(),
        "Basic realm=\"Staging\"".to_owned()
    )));
}

/// A fetch that fails with the credential on it says nothing of the secret.
#[test]
fn a_failed_signed_fetch_names_no_secret() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let origin = format!("http://{}", listener.local_addr().expect("address"));
    drop(listener);
    let local = vec![Origin::of(&format!("{origin}/")).expect("origin")];
    let agent = agents(Arc::new(RwLock::new(local)));
    let signed = signed_for(&format!("{origin}/"));
    let failure = fetch_blocking(
        &agent,
        &get(&format!("{origin}/"), &[]),
        1024,
        Some(&signed),
    )
    .expect_err("nothing listens");
    let shown = format!("{failure} {failure:?}");
    assert!(!shown.contains(SECRET), "{shown}");
    assert!(!shown.contains("YWRhOnRyYW5zcG9ydC"), "{shown}");
    assert!(!format!("{signed:?}").contains("YWRhOnRyYW5zcG9ydC"));
}

/// RB-099-30, security review: a request signed in over plain `http` is answered only by a
/// loopback address - a `*.localhost` name the system resolver sends to a public address gets
/// no credential, as nothing connects.
#[test]
fn a_signed_plain_http_request_reaches_only_a_loopback_address() {
    let public = addresses(&["93.184.216.34:8080", "10.0.0.5:8080"]);
    assert!(admitted_loopback(&public).is_err());
    let mixed = addresses(&["93.184.216.34:8080", "127.0.0.1:8080", "[::1]:8080"]);
    let kept = admitted_loopback(&mixed).expect("loopback");
    assert_eq!(&kept[..], &addresses(&["127.0.0.1:8080", "[::1]:8080"])[..]);
    let mapped = addresses(&["[::ffff:127.0.0.1]:8080", "[::ffff:93.184.216.34]:8080"]);
    assert_eq!(admitted_loopback(&mapped).expect("mapped").len(), 1);
    // The project's own `app.localhost` admits a public address for an unsigned request; a
    // signed one is held to loopback on top.
    let own = vec![Origin::of("http://app.localhost:8080/").expect("origin")];
    let resolved = addresses(&["93.184.216.34:8080"]);
    let admitted_unsigned =
        admitted(&uri("http://app.localhost:8080/"), &resolved, &own).expect("own origin");
    assert!(admitted_loopback(&admitted_unsigned[..]).is_err());
}

#[test]
fn only_a_signed_plain_http_request_takes_the_loopback_agent() {
    let local = signed_for("http://app.localhost:8080/");
    let secure = signed_for("https://staging.example.test/");
    assert!(needs_loopback("http://app.localhost:8080/a", Some(&local)));
    assert!(!needs_loopback("http://app.localhost:8080/a", None));
    assert!(!needs_loopback(
        "https://staging.example.test/",
        Some(&secure)
    ));
    // The credential does not go to another origin at all, so no agent needs to hold it.
    assert!(!needs_loopback(
        "http://other.localhost:8080/",
        Some(&local)
    ));
}
