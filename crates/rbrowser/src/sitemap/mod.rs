//! Sitemap capture (RB-050-05): every page of a site's sitemap in every breakpoint, in render
//! views of their own (windowless browsers, RB-090-83), while the grid stays usable. The plugin
//! `sitemap-capture` finds and picks the pages and renders the gallery; this module does what
//! needs the browser or the disk:
//!
//! - [`plan`]: the call and the project config become the plugin's source and rewrite and the
//!   breakpoints' render specs (`sitemap.*` held to its bounds by [`settings`]).
//! - [`runs`]: one run at a time - discover, `run.json`, the batch of `rb_engine::chromium` with
//!   parallelism, per-host throttle, retries and cancel, resume without a page taken twice, the
//!   gallery - against traits, so it is tested without a browser ([`status`] answers it).
//! - [`backend`]: the render views over the app's CDP connection, with each breakpoint's
//!   emulation, the wait conditions ([`scripts`]) and the screenshot within its own deadline;
//!   [`render_views`]: their windowless browsers, which the window makes at a marker URL.
//! - [`sink`]: the PNGs, the baseline comparison and `run.json`, off the async workers.
//! - [`app`]: the commands ([`defs`]: `sitemap.capture` `Leader C M`, `sitemap.cancel`
//!   `Leader C X`, `sitemap.gallery` `Leader C I`, `panels.sitemap` `Leader P G`), the MCP tools'
//!   entry points ([`tool`]) and the shell's progress; [`feedback`] the notices of a start,
//!   [`gallery`] the gallery's own window and [`gallery_page`] the run and the images the page
//!   in it shows (RB-090-86); [`http`] holds the request timeout and headers the plugins' HTTP
//!   transport (`plugins::services::http`) sends - signed in with the stored Basic auth
//!   credential of an environment's exact origin, so a discovery behind Basic auth reads the
//!   site's own `robots.txt` and sitemaps (RB-099-30, `crate::basic_auth::fetch`).
//!
//! - [`discover`]: the two-step start (RB-099-09) - `sitemap.capture` without arguments opens
//!   the start page, which finds the pages first ([`discovery`] keeps them, [`tree`] orders them
//!   by path segments) and captures the pages chosen; the MCP tool `sitemap_discover`
//!   ([`discover_tool`]).
//!
//! Output: `.rbrowser/out/sitemap-capture/<run>/<page>/<breakpoint>.png`, `run.json`,
//! `index.html`.

pub mod app;
pub mod backend;
pub mod defs;
pub mod discover;
pub mod discover_tool;
pub mod discovery;
pub mod feedback;
pub mod gallery;
pub mod gallery_page;
pub mod http;
mod job;
pub mod plan;
pub mod render_views;
pub mod runs;
pub mod scripts;
pub mod settings;
pub mod sink;
pub mod status;
pub mod tool;
pub mod tree;

pub use defs::register;
