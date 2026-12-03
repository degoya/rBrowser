//! Security review RB-090-06 (S9): every folder the core writes below `.rbrowser/out/` is an id
//! no plugin may take - a plugin of that id would write into it with `out-write`, without trust.
//! A new core folder that is not reserved fails here.

use rb_plugin_host::{CHECKS_DIR, RESERVED_IDS};

/// The folder below `.rbrowser/out/` a core path names: the segment after `out`.
fn below_out<'a>(path: &[&'a str]) -> &'a str {
    let at = path
        .iter()
        .position(|segment| *segment == "out")
        .expect("a path below .rbrowser/out/");
    path.get(at + 1).copied().expect("a folder below out/")
}

fn split(path: &str) -> Vec<&str> {
    path.split('/').collect()
}

#[test]
fn every_core_out_folder_is_a_reserved_plugin_id() {
    let state = crate::session_state::paths::default_name("default");
    let flows = split(crate::flows::result::OUT_DIR);
    let recordings = split(rb_sync::recorder::store::DEFAULT_DIR);
    let exports = split(rb_sync::recorder::exports::DEFAULT_EXPORTS_DIR);
    let folders = [
        CHECKS_DIR,
        crate::checks::export::target::EXPORTS_DIR,
        below_out(&crate::sitemap::discovery::DISCOVER_DIR),
        below_out(&crate::compare::runs::OUT_DIR),
        below_out(&crate::bug_report::bundle::REPORTS),
        below_out(&crate::video::settings::OUT_DIR),
        below_out(&crate::engine_compare::report::OUT_DIR),
        below_out(&rb_visual::settings::DEFAULT_DIR),
        below_out(&flows),
        below_out(&recordings),
        below_out(&exports),
        state.split('/').next().expect("a folder"),
    ];
    for folder in folders {
        assert!(RESERVED_IDS.contains(&folder), "{folder}");
    }
}
