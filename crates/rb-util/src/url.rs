//! The origin, host and authority of a URL and whether it is a web page, without a URL crate:
//! the views show web pages, so `http(s)` (and `ws(s)` for a host) is all the app and its plugins
//! compare. The percent coding once, strict and tolerant (RB-100-42).

/// The authority of `url` (`host[:port]`, an IPv6 literal in its brackets) as written, the user
/// info in front of the last `@` dropped; `None` without `://` or for an empty authority.
#[must_use]
pub fn authority_of(url: &str) -> Option<&str> {
    let (_, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let authority = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    (!authority.is_empty()).then_some(authority)
}

/// The host of an `http(s)` or `ws(s)` URL, lower case, without user info and port; an IPv6
/// literal keeps its brackets (`[::1]`). `None` for another scheme or a URL without a host.
#[must_use]
pub fn host_of(url: &str) -> Option<String> {
    let scheme = scheme_of(url)?;
    if !matches!(scheme.as_str(), "http" | "https" | "ws" | "wss") {
        return None;
    }
    let (host, _) = split_port(authority_of(url)?);
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// Whether `url` is a web page a view or a check may load: `http` or `https` with a host
/// ([`origin_of`] has one), and no whitespace or control character anywhere (nothing trimmed).
/// `http://`, `about:blank`, `file:`, `data:` and a bare host are none.
#[must_use]
pub fn is_web_url(url: &str) -> bool {
    origin_of(url).is_some() && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// The origin of an `http(s)` URL as `location.origin` gives it: `scheme://host[:port]` in lower
/// case, user info dropped, the scheme's default port (80, 443) dropped. `None` for another
/// scheme (`about:`, `file:`, `data:`, the app's own) or a URL without a host.
#[must_use]
pub fn origin_of(url: &str) -> Option<String> {
    let scheme = scheme_of(url)?;
    let default_port = match scheme.as_str() {
        "http" => "80",
        "https" => "443",
        _ => return None,
    };
    let (host, port) = split_port(authority_of(url)?);
    if host.is_empty() {
        return None;
    }
    let host = host.to_ascii_lowercase();
    match port {
        Some(port) if port != default_port => Some(format!("{scheme}://{host}:{port}")),
        _ => Some(format!("{scheme}://{host}")),
    }
}

/// `url` without the user info of its authority (`https://user:pw@host/` is
/// `https://host/`); an `@` in the path, the query or the fragment stays.
#[must_use]
pub fn without_user_info(url: &str) -> String {
    match user_info_span(url) {
        Some((start, end)) => format!("{}{}", &url[..start], &url[end..]),
        None => url.to_owned(),
    }
}

/// The byte range of `url`'s user info with its `@` (`user:pw@`), when it has one. Found where
/// a browser finds it: after every `/` and `\` that follows `://`, the authority ending at the
/// first `/`, `\`, `?` or `#` (`http:///user:pw@host/` signs in as `user`).
pub(crate) fn user_info_span(url: &str) -> Option<(usize, usize)> {
    let rest = url[url.find("://")? + 3..].trim_start_matches(['/', '\\']);
    let start = url.len() - rest.len();
    let authority = &rest[..rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len())];
    authority.rfind('@').map(|at| (start, start + at + 1))
}

/// `text` with every `%XX` escape decoded, strictly: `None` for a `%` without two hex digits
/// after it or bytes that are no UTF-8. An encoded `/`, `\` or NUL is decoded like any other
/// byte; a caller that resolves a path refuses them on top (the portal's `paths.rs`).
#[must_use]
pub fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        if byte == b'%' {
            out.push(escaped_byte(bytes, index)?);
            index += 3;
        } else {
            out.push(byte);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The bytes of `text` with every `%XX` escape decoded, tolerantly as a browser reads a URL: a
/// `%` without two hex digits after it stays as written, and the bytes need not be UTF-8.
#[must_use]
pub fn percent_decode_tolerant(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        let escaped = if byte == b'%' {
            escaped_byte(bytes, index)
        } else {
            None
        };
        match escaped {
            Some(decoded) => {
                out.push(decoded);
                index += 3;
            }
            None => {
                out.push(byte);
                index += 1;
            }
        }
    }
    out
}

/// `text` with every byte but the unreserved ones (`A-Z a-z 0-9 - . _ ~`, RFC 3986) as `%XX`,
/// so no `/`, `#`, `?`, `&` or `+` in it changes what a reader of the URL takes from it.
#[must_use]
pub fn percent_encode(text: &str) -> String {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push(char::from(DIGITS[usize::from(byte >> 4)]));
            out.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
        }
    }
    out
}

/// The byte the escape at `index` (its `%`) stands for: two hex digits after it, no sign.
fn escaped_byte(bytes: &[u8], index: usize) -> Option<u8> {
    let high = hex_digit(*bytes.get(index + 1)?)?;
    let low = hex_digit(*bytes.get(index + 2)?)?;
    Some(high * 16 + low)
}

fn hex_digit(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        b'A'..=b'F' => Some(digit - b'A' + 10),
        _ => None,
    }
}

/// The scheme in front of `://`, lower case.
fn scheme_of(url: &str) -> Option<String> {
    url.split_once("://")
        .map(|(scheme, _)| scheme.to_ascii_lowercase())
}

/// `authority` as host and port; an IPv6 literal keeps its brackets.
fn split_port(authority: &str) -> (&str, Option<&str>) {
    if authority.starts_with('[') {
        let end = authority.find(']').map_or(authority.len(), |at| at + 1);
        let (host, rest) = authority.split_at(end);
        return (host, rest.strip_prefix(':'));
    }
    match authority.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (authority, None),
    }
}

#[cfg(test)]
#[path = "url_tests.rs"]
mod tests;
