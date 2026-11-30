//! The HTTP transport of the plugins' `http` capability (Charge 6): the host has checked the URL
//! (`http`/`https`, no credentials) and the rate already. Only `GET` and `HEAD` go out, with the
//! plugin's `Accept` and `Accept-Language` and no other header a plugin names (no cookie, no
//! authorization), no proxy, a redirect is answered and never followed, at most
//! `max_response_bytes` of the body are read, and the answer carries only the headers
//! [`RESPONSE_HEADERS`] names (a `Set-Cookie` without its value).
//!
//! The one header the host adds itself is the stored Basic auth credential of an environment
//! (RB-099-30, `crate::basic_auth::fetch`): only to a request of that environment's exact origin
//! ([`Authorization::value_for`]), never one a plugin can see or set.
//!
//! The names are resolved by [`GuardedResolver`]: every address of a name outside the project's
//! own origins must be public ([`super::net`]), and the connection goes only to an address it
//! let through, so DNS rebinding finds no second lookup to change. A refused address is
//! `plugins.error.http_url_denied`.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, RwLock};

use rb_plugin_types::{Failure, FailureKind, HttpRequest, HttpResponse, codes};
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{ArrayVec, DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

use super::net::{Origin, is_public};
use crate::basic_auth::fetch::Authorization;
use crate::sitemap::http::{TIMEOUT, outgoing};

/// The answer headers a plugin sees, lower-case: what a crawler and the SEO checks read, and the
/// security headers the security-headers check reads (RB-093-03), and the challenge of an answer
/// that asks for a sign-in (RB-099-30). `set-cookie` passes without its value ([`passed_value`]);
/// a `cookie` never.
pub const RESPONSE_HEADERS: [&str; 20] = [
    "content-encoding",
    "content-language",
    "content-length",
    "content-type",
    "last-modified",
    "link",
    "location",
    "x-robots-tag",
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
];

/// A header's value as a plugin gets it: a `Set-Cookie` line keeps its name and the attributes it
/// knows, each value checked against its form, and loses its value (`sid=SECRET; Secure` ->
/// `sid=; Secure`; a line without `=` passes as empty). What does not fit - a folded second
/// cookie, an unknown token, a quoted value split at its `;` - is left out, so no fragment of a
/// value reaches the plugin. Every other header passes as it came.
#[must_use]
pub fn passed_value(name: &str, value: &str) -> String {
    if name != "set-cookie" {
        return value.to_owned();
    }
    let mut parts = value.split(';');
    let Some((cookie, _)) = parts.next().and_then(|pair| pair.split_once('=')) else {
        return String::new();
    };
    let mut line = format!("{}=", cookie.trim());
    for attribute in parts.filter_map(known_attribute) {
        line.push_str("; ");
        line.push_str(&attribute);
    }
    line
}

/// `token` as a known `Set-Cookie` attribute whose value has its form, else `None`.
fn known_attribute(token: &str) -> Option<String> {
    let token = token.trim();
    let (key, value) = token.split_once('=').map_or((token, None), |(key, value)| {
        (key.trim(), Some(value.trim()))
    });
    let fits = |allowed: fn(char) -> bool, max: usize| {
        value.is_some_and(|value| {
            !value.is_empty() && value.len() <= max && value.chars().all(allowed)
        })
    };
    let ok = match key.to_ascii_lowercase().as_str() {
        "secure" | "httponly" | "partitioned" => value.is_none(),
        "samesite" | "priority" => fits(|c| c.is_ascii_alphabetic(), 16),
        "max-age" => fits(|c| c.is_ascii_digit() || c == '-', 20),
        "domain" => fits(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-', 253),
        "path" => fits(|c| c.is_ascii_graphic() && c != ',' && c != ';', 1024),
        "expires" => fits(|c| c.is_ascii_alphanumeric() || " ,:-".contains(c), 40),
        _ => false,
    };
    ok.then(|| token.to_owned())
}

/// The origins the plugins may reach on a non-public address: the open project's own.
pub type LocalOrigins = Arc<RwLock<Vec<Origin>>>;

/// Why a name was not resolved for a plugin: its addresses are not public.
#[derive(Debug)]
pub struct AddressRefused;

impl std::fmt::Display for AddressRefused {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("the address is not public")
    }
}

impl std::error::Error for AddressRefused {}

/// The addresses of `uri` a plugin may connect to: all of them for one of `local` origins, else
/// only the public ones - and none is an error.
///
/// # Errors
///
/// No address is left ([`AddressRefused`] inside `ureq::Error::Other`).
pub fn admitted(
    uri: &Uri,
    addresses: &[SocketAddr],
    local: &[Origin],
) -> Result<ResolvedSocketAddrs, ureq::Error> {
    let own = Origin::of_uri(uri).is_some_and(|origin| local.contains(&origin));
    let mut kept: ResolvedSocketAddrs =
        ArrayVec::from_fn(|_| SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)));
    for address in addresses
        .iter()
        .filter(|address| own || is_public(address.ip()))
    {
        if kept.try_push(*address).is_err() {
            break;
        }
    }
    if kept.is_empty() {
        Err(ureq::Error::Other(Box::new(AddressRefused)))
    } else {
        Ok(kept)
    }
}

/// The addresses of `addresses` a request signed in over plain `http` may connect to: loopback
/// only (127.0.0.0/8, `::1`, the IPv4-mapped forms), and none is an error (RB-099-30, security
/// review). A `*.localhost` name counts as this machine for the credential's origin, but the
/// system resolver may send it to real DNS, which must not get the credential in clear.
///
/// # Errors
///
/// No loopback address is left ([`AddressRefused`] inside `ureq::Error::Other`).
pub fn admitted_loopback(addresses: &[SocketAddr]) -> Result<ResolvedSocketAddrs, ureq::Error> {
    let mut kept: ResolvedSocketAddrs =
        ArrayVec::from_fn(|_| SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)));
    for address in addresses
        .iter()
        .filter(|address| address.ip().to_canonical().is_loopback())
    {
        if kept.try_push(*address).is_err() {
            break;
        }
    }
    if kept.is_empty() {
        Err(ureq::Error::Other(Box::new(AddressRefused)))
    } else {
        Ok(kept)
    }
}

/// The system resolver, its answer held to [`admitted`] - and to [`admitted_loopback`] for the
/// agent of signed plain-`http` requests.
#[derive(Debug)]
pub struct GuardedResolver {
    inner: DefaultResolver,
    local: LocalOrigins,
    loopback_only: bool,
}

impl Resolver for GuardedResolver {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let addresses = self.inner.resolve(uri, config, timeout)?;
        let local = self
            .local
            .read()
            .map(|local| local.clone())
            .unwrap_or_default();
        let kept = admitted(uri, &addresses, &local)?;
        if self.loopback_only {
            admitted_loopback(&kept[..])
        } else {
            Ok(kept)
        }
    }
}

/// The agents of the plugins' fetches: `open` for every request, `loopback` - its resolver
/// admitting loopback addresses only - for a request that carries the host's Basic auth
/// credential over plain `http` (RB-099-30).
#[derive(Clone)]
pub struct Agents {
    open: ureq::Agent,
    loopback: ureq::Agent,
}

/// The plugins' [`Agents`] over the project's own origins `local`.
pub fn agents(local: LocalOrigins) -> Agents {
    Agents {
        open: agent(Arc::clone(&local), false),
        loopback: agent(local, true),
    }
}

/// The agent whose resolver holds to [`admitted`], and with `loopback_only` also to
/// [`admitted_loopback`].
fn agent(local: LocalOrigins, loopback_only: bool) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .max_redirects(0)
        .http_status_as_error(false)
        .proxy(None)
        .user_agent(concat!("rBrowser/", env!("CARGO_PKG_VERSION"), " (plugin)"))
        .build();
    ureq::Agent::with_parts(
        config,
        DefaultConnector::default(),
        GuardedResolver {
            inner: DefaultResolver::default(),
            local,
            loopback_only,
        },
    )
}

fn failed(error: &ureq::Error) -> Failure {
    if let ureq::Error::Other(inner) = error
        && inner.is::<AddressRefused>()
    {
        return Failure::coded(FailureKind::AccessDenied, codes::HTTP_URL_DENIED)
            .with_param("reason", "address");
    }
    // No error repeats a secret the request carried (RB-099-30).
    Failure::coded(FailureKind::Io, codes::HTTP_FAILED)
        .with_param("reason", rb_diag::redact::redact(&error.to_string()))
}

/// Whether a request of `url` signed in with `authorization` goes over plain `http`: then only a
/// loopback address may answer it ([`admitted_loopback`]).
#[must_use]
pub fn needs_loopback(url: &str, authorization: Option<&Authorization>) -> bool {
    authorization
        .is_some_and(|signed| signed.value_for(url).is_some() && signed.origin().scheme() == "http")
}

/// One request on a blocking thread's time; `authorization` goes out only when the request's
/// origin is the one it was made for, and over plain `http` only to a loopback address - a name
/// that resolves elsewhere is refused before anything is sent (`plugins.error.http_url_denied`).
pub fn fetch_blocking(
    agents: &Agents,
    request: &HttpRequest,
    limit: u64,
    authorization: Option<&Authorization>,
) -> Result<HttpResponse, Failure> {
    let agent = if needs_loopback(&request.url, authorization) {
        &agents.loopback
    } else {
        &agents.open
    };
    let call = match request.method.to_ascii_uppercase().as_str() {
        "GET" => agent.get(&request.url),
        "HEAD" => agent.head(&request.url),
        _ => {
            return Err(
                Failure::coded(FailureKind::NotSupported, codes::HTTP_FAILED)
                    .with_param("reason", "only GET and HEAD"),
            );
        }
    };
    let call = outgoing(request)
        .into_iter()
        .fold(call, |call, (name, value)| call.header(name, value));
    let call = match authorization.and_then(|signed| signed.value_for(&request.url)) {
        Some(value) => call.header("Authorization", value),
        None => call,
    };
    let mut response = call.call().map_err(|error| failed(&error))?;
    let status = response.status().as_u16();
    let headers = response
        .headers()
        .iter()
        .filter(|(name, _)| RESPONSE_HEADERS.contains(&name.as_str()))
        .filter_map(|(name, value)| {
            let value = passed_value(name.as_str(), value.to_str().ok()?);
            Some((name.as_str().to_owned(), value))
        })
        .collect();
    let body = if request.method.eq_ignore_ascii_case("HEAD") {
        Vec::new()
    } else {
        response
            .body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
            .map_err(|error| {
                Failure::coded(FailureKind::Limit, codes::TOO_LARGE)
                    .with_param("reason", error.to_string())
            })?
    };
    Ok(HttpResponse {
        status,
        headers,
        body,
    })
}

#[cfg(test)]
#[path = "http_tests.rs"]
mod tests;
