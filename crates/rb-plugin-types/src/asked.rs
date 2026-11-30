//! A check that reads only the pages the views show, held to a run that asks for another page
//! (`checks_run`'s `url`, RB-099-43): [`CheckContext::views_page_only`] answers it with the skip
//! of [`Failure::url_unchecked`], so the runner never files the view's findings under the page
//! asked for.

use crate::{CheckContext, Failure, FailureKind, codes};

/// The longest URL the skip names.
const SHOWN_CHARS: usize = 200;

/// `url` as two pages compare: without outer whitespace and fragment, scheme and host in lower
/// case, no user name or password, no default port, a path without its trailing `/` (a server's
/// redirect from `/docs` to `/docs/` is the same page), an empty path `/`.
fn page_key(url: &str) -> String {
    let url = crate::normalize_url(url);
    let Some((scheme, rest)) = url.split_once("://") else {
        return url;
    };
    let scheme = scheme.to_ascii_lowercase();
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host)
        .to_ascii_lowercase();
    let host = match (scheme.as_str(), host.rsplit_once(':')) {
        ("http", Some((name, "80"))) | ("https", Some((name, "443"))) => name.to_owned(),
        _ => host,
    };
    let (path, query) = tail.split_at(tail.find('?').unwrap_or(tail.len()));
    let path = path.trim_end_matches('/');
    format!("{scheme}://{host}/{}{query}", path.trim_start_matches('/'))
}

/// `url` as the skip names it: without a user name or password, at most [`SHOWN_CHARS`].
fn shown(url: &str) -> String {
    let url = crate::normalize_url(url);
    let clean = match url.split_once("://") {
        Some((scheme, rest)) => {
            let end = rest.find(['/', '?']).unwrap_or(rest.len());
            let (authority, tail) = rest.split_at(end);
            let host = authority
                .rsplit_once('@')
                .map_or(authority, |(_, host)| host);
            format!("{scheme}://{host}{tail}")
        }
        None => url,
    };
    clean.chars().take(SHOWN_CHARS).collect()
}

impl CheckContext {
    /// The page the run asked for when it is another than the one the job's view showed - or
    /// any page asked for in a job without a view; `None` when the run checks the views' own
    /// pages.
    #[must_use]
    pub fn asked_other_page(&self) -> Option<String> {
        let asked = self.asked_url()?;
        match self.view_url() {
            Some(own) if page_key(&own) == page_key(&asked) => None,
            _ => Some(crate::normalize_url(&asked)),
        }
    }

    /// For a check that reads only the page a view shows: `Ok` when the run checks that page,
    /// else the skip of [`Failure::url_unchecked`] with [`codes::URL_VIEW_ONLY`] naming the page
    /// asked for (`url`). The first line of such a plugin's `check.run`.
    ///
    /// # Errors
    ///
    /// The skip, when the run asked for another page than the view's.
    pub fn views_page_only(&self) -> Result<(), Failure> {
        match self.asked_other_page() {
            None => Ok(()),
            Some(url) => Err(Failure::url_unchecked(
                Failure::coded(FailureKind::NotSupported, codes::URL_VIEW_ONLY)
                    .with_param("url", shown(&url)),
            )),
        }
    }
}

#[cfg(test)]
#[path = "asked_tests.rs"]
mod tests;
