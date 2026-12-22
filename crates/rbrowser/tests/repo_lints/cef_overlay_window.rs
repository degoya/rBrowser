//! Guards the layout of the window that holds overlay views (RB-100-20).
//!
//! `CefWindow::AddOverlayView` adds an empty view to the window's own children for each overlay.
//! Under the window's default fill layout it covers the whole window; on macOS, where the view
//! tree decides which view a click belongs to, it then takes every click and hover meant for the
//! shell. A box layout gives it no height. No platform here shows the effect, so the source is
//! held to it.

use crate::workspace_root;

/// Whether the window delegate in `source` lays its window out by a box before it adds a child.
fn lays_out_by_a_box(source: &str) -> bool {
    match (
        source.find("window.set_to_box_layout("),
        source.find("window.add_child_view("),
    ) {
        (Some(layout), Some(child)) => layout < child,
        _ => false,
    }
}

#[test]
fn the_main_window_is_laid_out_by_a_box() {
    let path = workspace_root().join("crates/rbrowser/src/cef_app/window.rs");
    let source = std::fs::read_to_string(&path).expect("the main window's source");
    assert!(
        lays_out_by_a_box(&source),
        "the main window must set a box layout before its first child: under the default fill \
         layout the overlays' helper views cover the toolbar on macOS (RB-100-20)"
    );
}

#[test]
fn a_window_without_a_box_layout_is_found() {
    assert!(!lays_out_by_a_box("window.add_child_view(root);"));
    assert!(!lays_out_by_a_box(
        "window.set_to_fill_layout(); window.add_child_view(root);"
    ));
    assert!(!lays_out_by_a_box(
        "window.add_child_view(root); window.set_to_box_layout(None);"
    ));
    assert!(lays_out_by_a_box(
        "window.set_to_box_layout(None); window.add_child_view(root);"
    ));
}
