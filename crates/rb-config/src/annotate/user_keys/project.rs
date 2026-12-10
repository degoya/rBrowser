//! The user settings keys of the Project category (`settings.json`), in display order.

use rb_settings::Category;

use crate::annotate::{KeyDef, key};

/// The Project category's keys, in their order.
pub(super) const KEYS: &[KeyDef] = &[
    // Copying cookies into Firefox and WebKit (RB-040-05), beside the sessions they follow.
    key("engines.cookies.copy", Category::Project, "sessions"),
    key(
        "engines.cookies.domainFilter",
        Category::Project,
        "sessions",
    ),
    key("engines.cookies.exclude", Category::Project, "sessions"),
    key("engines.cookies.reload", Category::Project, "sessions"),
    // New bookmarks as paths that follow the environment (RB-080-48), beside the bookmarks.
    key(
        "bookmarks.followEnvironment",
        Category::Project,
        "bookmarks",
    ),
];
