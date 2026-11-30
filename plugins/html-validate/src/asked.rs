//! The page a checks run asks for (`checks_run`'s `url`, RB-099-42) when it is not the one the
//! view shows: no view holds its source, so it is fetched through the host's `http` capability -
//! one `GET` per hop, the redirects followed here (the host answers a redirect, never follows it)
//! up to [`MAX_HOPS`], a loop stopped, never a hop from a public site to this machine or the local
//! network. The host signs a request of an environment's exact origin in with the Basic auth
//! credential stored for it (RB-099-30), which the plugin never sees.
//!
//! Whatever keeps the page from being read - the capability missing, an address the host refuses,
//! a sign-in still asked for, an error status, another type than HTML, a page beyond
//! [`MAX_SOURCE_BYTES`] - is a [`Failure::url_unchecked`]: the check runner shows the job
//! skipped with that reason, never done with the findings of the view's own page.

use plugin_util::url::Url;
use rb_plugin_api::{Failure, FailureKind, HttpRequest, HttpResponse, PluginHost};

use crate::key;
use crate::source::{MAX_SOURCE_BYTES, Served, reason};

/// The most redirects followed.
pub const MAX_HOPS: usize = 10;
/// The `Accept` header of the request: a page, as a browser asks for it.
const ACCEPT: &str = "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8";
/// The longest URL a failure names.
const SHOWN_CHARS: usize = 200;

fn without_fragment(url: &str) -> &str {
    url.split_once('#').map_or(url, |(page, _)| page)
}

/// Whether `a` and `b` name the same page: equal once read as URLs (`Url::parse`: scheme and
/// host in lower case, an empty path `/`, `.` and `..` resolved, no fragment), else equal as text
/// without their fragments.
fn same_page(a: &str, b: &str) -> bool {
    match (Url::parse(a), Url::parse(b)) {
        (Some(a), Some(b)) => a == b,
        _ => without_fragment(a.trim()) == without_fragment(b.trim()),
    }
}

/// The page `asked` names - the page the run asked for ([`rb_plugin_api::CheckContext::asked_url`],
/// never the view's page the runner fills in otherwise) - when it is another than `own`, the
/// page the run's view shows now (`None` without one): without its fragment. A run that asks for
/// nothing, or for the view's own page, has none.
#[must_use]
pub fn other_page(asked: Option<&str>, own: Option<&str>) -> Option<String> {
    let asked = without_fragment(asked?.trim());
    match own {
        Some(own) if same_page(own, asked) => None,
        _ => Some(asked.to_owned()),
    }
}

/// `url` as a failure names it: without a user name or password, at most [`SHOWN_CHARS`].
fn shown(url: &str) -> String {
    let url = without_fragment(url);
    let clean = match url.split_once("://") {
        Some((scheme, rest)) => {
            let end = rest.find(['/', '?']).unwrap_or(rest.len());
            let (authority, tail) = rest.split_at(end);
            let host = authority
                .rsplit_once('@')
                .map_or(authority, |(_, host)| host);
            format!("{scheme}://{host}{tail}")
        }
        None => url.to_owned(),
    };
    clean.chars().take(SHOWN_CHARS).collect()
}

/// The skip of `url` with the plugin's reason `name` (`errors.<name>`).
fn skip(url: &str, kind: FailureKind, name: &str) -> Failure {
    Failure::url_unchecked(Failure::coded(kind, &key("errors", name)).with_param("url", shown(url)))
}

/// The skip of `url` when the run has no view to validate it in (`errors.url_no_view`).
#[must_use]
pub fn no_view(url: &str) -> Failure {
    skip(url, FailureKind::NotSupported, "url_no_view")
}

fn unfetched(url: &str, why: &str) -> Failure {
    skip(url, FailureKind::NotFound, "url_unfetched").with_param("reason", why)
}

fn header<'a>(answer: &'a HttpResponse, name: &str) -> Option<&'a str> {
    answer
        .headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

/// Whether `answer` asks for a sign-in: `401` with `WWW-Authenticate`, `407` with
/// `Proxy-Authenticate`. Its body is the auth layer's, not the page's.
fn asks_sign_in(answer: &HttpResponse) -> bool {
    match answer.status {
        401 => header(answer, "www-authenticate").is_some(),
        407 => header(answer, "proxy-authenticate").is_some(),
        _ => false,
    }
}

/// Whether `answer` is HTML: by its `Content-Type`, any page without one.
fn is_html(answer: &HttpResponse) -> bool {
    header(answer, "content-type").is_none_or(|kind| {
        let kind = kind.to_ascii_lowercase();
        kind.contains("text/html") || kind.contains("application/xhtml+xml")
    })
}

/// The final answer of `start`, its redirects followed.
fn follow(host: &mut dyn PluginHost, url: &str, start: &Url) -> Result<HttpResponse, Failure> {
    let mut current = start.clone();
    let mut seen = vec![current.to_string()];
    loop {
        let request = HttpRequest {
            method: "GET".to_owned(),
            url: current.to_string(),
            headers: vec![("accept".to_owned(), ACCEPT.to_owned())],
            body: Vec::new(),
        };
        let answer = host
            .fetch(&request)
            .map_err(|failure| unfetched(url, &reason(&failure)))?;
        if !(300..400).contains(&answer.status) || answer.status == 304 {
            return Ok(answer);
        }
        let location = header(&answer, "location").unwrap_or_default();
        let next = current
            .join(location)
            .filter(|next| start.is_local() || !next.is_local())
            .ok_or_else(|| unfetched(url, "a redirect to an address that is not followed"))?;
        if seen.len() > MAX_HOPS || seen.contains(&next.to_string()) {
            return Err(unfetched(url, "too many redirects"));
        }
        seen.push(next.to_string());
        current = next;
    }
}

/// The source of the page `url` as the server sends it, named by `url` (without its fragment),
/// the address asked for, even after a redirect.
///
/// # Errors
///
/// Always a [`Failure::url_unchecked`] with `url`: `errors.url_unfetched` (`reason`: not an
/// address to fetch, the host's refusal or failure, a redirect not followed),
/// `errors.url_sign_in` and `errors.url_status` (`status`), `errors.url_not_html` (`type`),
/// `errors.url_too_large` (`size`, `limit` in KiB).
pub fn fetch(host: &mut dyn PluginHost, url: &str) -> Result<Served, Failure> {
    let start = Url::parse(url).ok_or_else(|| unfetched(url, "not an http(s) address to fetch"))?;
    let answer = follow(host, url, &start)?;
    if asks_sign_in(&answer) {
        return Err(
            skip(url, FailureKind::AccessDenied, "url_sign_in").with_param("status", answer.status)
        );
    }
    if !(200..300).contains(&answer.status) {
        return Err(
            skip(url, FailureKind::NotFound, "url_status").with_param("status", answer.status)
        );
    }
    if !is_html(&answer) {
        let kind: String = header(&answer, "content-type")
            .unwrap_or_default()
            .chars()
            .take(100)
            .collect();
        return Err(skip(url, FailureKind::NotSupported, "url_not_html").with_param("type", kind));
    }
    if answer.body.len() > MAX_SOURCE_BYTES {
        return Err(skip(url, FailureKind::Limit, "url_too_large")
            .with_param("size", answer.body.len().div_ceil(1024))
            .with_param("limit", MAX_SOURCE_BYTES / 1024));
    }
    Ok(Served {
        url: without_fragment(url).to_owned(),
        text: String::from_utf8_lossy(&answer.body).into_owned(),
    })
}

#[cfg(test)]
#[path = "asked_tests.rs"]
mod tests;
