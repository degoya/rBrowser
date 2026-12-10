//! Whether an answer asks for a sign-in (RB-099-30): `401` with `WWW-Authenticate`, `407` with
//! `Proxy-Authenticate`. Its headers and body are the auth layer's, not the page's. Once the
//! copies of `plugins/html-validate`, `plugins/pwa-check`, `plugins/security-headers` and
//! `plugins/seo` (RB-100-44); `std` only.

/// Whether an answer of `status` asks for a sign-in; `has_header` says whether the answer carries
/// a header, named in lower case.
#[must_use]
pub fn asks_sign_in(status: u16, has_header: impl Fn(&str) -> bool) -> bool {
    match status {
        401 => has_header("www-authenticate"),
        407 => has_header("proxy-authenticate"),
        _ => false,
    }
}

#[cfg(test)]
#[path = "auth_tests.rs"]
mod tests;
