use serde_json::json;

use super::*;

#[test]
fn the_hide_is_called_with_its_global_and_its_bound() {
    let script = hide();
    assert!(script.starts_with("(// The hide"), "{script}");
    assert!(
        script.ends_with(&format!("\n)(\"{KEPT}\",{MAX_ELEMENTS})")),
        "{script}"
    );
}

#[test]
fn the_hide_finds_fixed_and_stuck_sticky_elements_in_open_shadow_roots_too() {
    let script = hide();
    assert!(script.contains("position === 'fixed'"));
    // A sticky element only while it is away from its place in the flow.
    assert!(script.contains("position === 'sticky' && stuck(element, style)"));
    assert!(script.contains("style.setProperty('position', 'static', 'important')"));
    assert!(script.contains("if (element.shadowRoot) roots.push(element.shadowRoot)"));
    assert!(script.contains("if (all.length >= max) break;"));
}

#[test]
fn the_hide_keeps_only_the_properties_it_changes_and_gives_back_what_is_in_place_again() {
    let script = hide();
    // The element's own values and priorities, kept before the change...
    let kept = script
        .find("style.getPropertyPriority(name)")
        .expect("kept");
    let hidden = script
        .find("style.setProperty('visibility', 'hidden', 'important')")
        .expect("hidden");
    assert!(kept < hidden, "{script}");
    for name in [
        "'visibility'",
        "'transition-property'",
        "'transition-delay'",
    ] {
        assert!(script.contains(name), "{name}");
    }
    assert!(script.contains("style.setProperty('transition', 'none', 'important')"));
    // ...one no longer fixed or stuck given back; a list an earlier capture left taken over.
    assert!(script.contains("restore(element, saved);"));
    assert!(script.contains("globalThis[key] instanceof Map ? globalThis[key]"));
    assert!(
        !script.contains("getAttribute('style'),"),
        "never the whole attribute"
    );
}

#[test]
fn the_show_puts_back_each_property_and_forgets_the_list() {
    let script = show();
    assert!(script.ends_with(&format!("\n)(\"{KEPT}\")")), "{script}");
    assert!(script.contains("delete globalThis[key];"));
    assert!(script.contains("if (value) style.setProperty(name, value, priority);"));
    assert!(script.contains("else style.removeProperty(name);"));
    assert!(
        script.contains("if (saved.bare && style.length === 0) element.removeAttribute('style');")
    );
    assert!(
        !script.contains("setAttribute('style'"),
        "never the whole attribute"
    );
}

#[test]
fn the_answers_are_counts() {
    assert_eq!(count(&json!({ "hidden": 3 }), "hidden"), Some(3));
    assert_eq!(count(&json!({ "shown": 0 }), "shown"), Some(0));
    assert_eq!(count(&json!({ "hidden": -1 }), "hidden"), None);
    assert_eq!(count(&json!({ "x": 0 }), "hidden"), None);
    assert_eq!(count(&json!(null), "hidden"), None);
    assert_eq!(
        count(&json!({ "hidden": 1_000_000_000_000_u64 }), "hidden"),
        Some(u32::MAX)
    );
}
