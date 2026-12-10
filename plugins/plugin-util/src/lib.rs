//! The helpers rBrowser's first-party plugins carried two or three copies of (RB-094-11, the
//! audit of RB-094-10; RB-100-44), once: built into each plugin's wasm32 component as a path
//! dependency, like `plugins/schema-org`, and tested here natively (`scripts/check.sh`, plugin
//! tests).
//!
//! - [`url`]: just enough of an `http(s)` URL for a crawl (`plugins/seo`,
//!   `plugins/sitemap-capture`), and a URL without its fragment; `std` only.
//! - [`robots`]: `robots.txt` (RFC 9309) for one product token (the same two); `std` only.
//! - [`base64`]: standard base64 for `data:` URIs (`plugins/pwa-check`, `plugins/seo`); `std`
//!   only.
//! - [`auth`]: whether an answer asks for a sign-in; `std` only.
//! - [`color`]: sRGB colours and their WCAG contrast (`plugins/peek`, `plugins/color-picker`);
//!   `std` only.
//! - [`levels`]: the person's levels of a check plugin's own rules (`plugins/outline`,
//!   `plugins/responsive-images`, `plugins/security-headers`, `plugins/network-panel`); on the
//!   plugin contract.
//! - [`mark`]: an element marked in the views over CDP (`plugins/outline`,
//!   `plugins/responsive-images`); on the plugin contract.
//! - [`settings`]: a plugin's settings as JSON, a flag and a bounded number; on the plugin
//!   contract.
//! - [`finding`]: a finding as a tool answers it; on the plugin contract.
//!
//! No platform code and no WASI: `std`, the plugin contract (`rb-plugin-api`, itself built for
//! wasm32) and `serde_json`, which every plugin that uses the last ones already carries. A plugin
//! keeps its module path (`crate::url`) as a re-export, so its own code stays as it was; the
//! tests of the shared code run here once.

pub mod auth;
pub mod base64;
pub mod color;
pub mod finding;
pub mod levels;
pub mod mark;
pub mod robots;
pub mod settings;
pub mod url;
