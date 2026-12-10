use serde_json::json;

use super::*;

/// RB-090-52: `capture.video.format` is gone; a file that still sets it loads, the key is
/// dropped with one warning that says why, and nothing else is touched.
#[test]
fn a_retired_key_is_dropped_with_a_warning() {
    let mut value = json!({
        "version": 1,
        "capture": { "video": { "format": "mp4", "fps": 24 } }
    });
    let warnings = strip_retired(&mut value);
    assert_eq!(
        value,
        json!({ "version": 1, "capture": { "video": { "fps": 24 } } })
    );
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].key, RETIRED_KEY);
    assert_eq!(warnings[0].path, "/capture/video/format");
    assert!(
        warnings[0].message.contains("capture.video.format"),
        "{}",
        warnings[0].message
    );
    assert!(
        warnings[0].message.contains("WebM"),
        "{}",
        warnings[0].message
    );
}

#[test]
fn a_file_without_retired_keys_is_left_alone() {
    let mut value = json!({ "capture": { "video": { "fps": 24 } }, "format": "mp4" });
    let before = value.clone();
    assert!(strip_retired(&mut value).is_empty());
    assert_eq!(value, before, "only the retired key's own place counts");
    let mut odd = json!({ "capture": "not an object" });
    assert!(strip_retired(&mut odd).is_empty());
}

/// The project config: an old `config.json` with the key loads and names it.
#[test]
fn an_old_project_config_with_the_format_still_loads() {
    let dir = tempfile::tempdir().expect("tempdir");
    let rbrowser = dir.path().join(".rbrowser");
    std::fs::create_dir_all(&rbrowser).expect("folder");
    std::fs::write(
        rbrowser.join("config.json"),
        r#"{ "version": 1, "capture": { "video": { "format": "mp4", "quality": 70 } } }"#,
    )
    .expect("config");
    let loaded = crate::load_project(dir.path()).expect("loads");
    assert_eq!(loaded.config.capture.video.quality, Some(70));
    assert!(
        loaded
            .warnings
            .iter()
            .any(|warning| warning.key == RETIRED_KEY),
        "{:?}",
        loaded.warnings
    );
}

/// The user settings: an old `settings.json` with the key loads and names it.
#[test]
fn old_user_settings_with_the_format_still_load() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{ "capture": { "video": { "format": "mp4", "fps": 15 } } }"#,
    )
    .expect("settings");
    let (settings, warnings) = crate::load_user_settings_with_warnings(&path).expect("loads");
    assert_eq!(settings.capture.video.fps, Some(15));
    assert!(
        warnings.iter().any(|warning| warning.key == RETIRED_KEY),
        "{warnings:?}"
    );
}

/// RB-090-71: the label strip's vitals became the vitals bar; a file that switched them off
/// keeps them off - the old value moves to `ui.viewFooter.vitals`, quietly.
#[test]
fn a_moved_key_takes_its_value_to_the_new_place() {
    let mut value = json!({
        "ui": { "cellLabel": { "vitals": false, "address": "always" }, "viewFooter": { "wrap": "never" } }
    });
    move_keys(&mut value);
    assert_eq!(
        value,
        json!({
            "ui": {
                "cellLabel": { "address": "always" },
                "viewFooter": { "wrap": "never", "vitals": false }
            }
        })
    );
    // Without the new key's parent it is made.
    let mut bare = json!({ "ui": { "cellLabel": { "vitals": false } } });
    move_keys(&mut bare);
    assert_eq!(
        bare,
        json!({ "ui": { "cellLabel": {}, "viewFooter": { "vitals": false } } })
    );
}

#[test]
fn a_new_key_already_set_wins_over_the_moved_one() {
    let mut value = json!({
        "ui": { "cellLabel": { "vitals": false }, "viewFooter": { "vitals": true } }
    });
    move_keys(&mut value);
    assert_eq!(
        value,
        json!({ "ui": { "cellLabel": {}, "viewFooter": { "vitals": true } } })
    );
    let mut none = json!({ "ui": { "viewFooter": { "vitals": false } } });
    let before = none.clone();
    move_keys(&mut none);
    assert_eq!(none, before);
}

/// The user settings file: an old file with the vitals switched off loads with the bar off.
#[test]
fn an_old_settings_file_keeps_the_vitals_off() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{ "version": 1, "ui": { "cellLabel": { "vitals": false, "engineStatus": false } } }"#,
    )
    .expect("settings");
    let (settings, warnings) = crate::load_user_settings_with_warnings(&path).expect("loads");
    assert!(!settings.ui.view_footer.vitals, "the bar stays off");
    assert!(!settings.ui.cell_label.engine_status);
    assert!(warnings.is_empty(), "a quiet move: {warnings:?}");
}

/// RB-100-43: `sitemap.hideSelectors` joined `capture.hideSelectors` at every capture; loading
/// now moves its selectors there once, so nothing reads the old key again.
#[test]
fn the_old_sitemap_list_alone_becomes_the_capture_list() {
    let mut value = json!({ "sitemap": { "hideSelectors": ["#promo"], "parallel": 2 } });
    join_lists(&mut value);
    assert_eq!(
        value,
        json!({ "sitemap": { "parallel": 2 }, "capture": { "hideSelectors": ["#promo"] } })
    );
}

#[test]
fn the_capture_list_alone_is_left_alone() {
    let mut value = json!({ "capture": { "hideSelectors": ["#own"] }, "sitemap": {} });
    let before = value.clone();
    join_lists(&mut value);
    assert_eq!(value, before);
}

/// Neither list wins: both counted at every capture before (the old one joined the new one), so
/// the capture list keeps its own entries first and gains the old ones it lacks, each once.
#[test]
fn both_lists_join_without_duplicates() {
    let mut value = json!({
        "capture": { "hideSelectors": ["#own", "#shared"], "hideBanners": true },
        "sitemap": { "hideSelectors": ["#shared", "#old"] }
    });
    join_lists(&mut value);
    assert_eq!(
        value,
        json!({
            "capture": { "hideSelectors": ["#own", "#shared", "#old"], "hideBanners": true },
            "sitemap": {}
        })
    );
}

/// The capture list holds at most 200 selectors (its schema); the join stops there, so the
/// joined list still loads instead of being refused as a whole.
#[test]
fn the_join_stops_at_the_capture_lists_bound() {
    let own: Vec<String> = (0..199).map(|n| format!("#own-{n}")).collect();
    let mut value = json!({
        "capture": { "hideSelectors": own },
        "sitemap": { "hideSelectors": ["#old-1", "#old-2"] }
    });
    join_lists(&mut value);
    let joined = value["capture"]["hideSelectors"]
        .as_array()
        .expect("a list");
    assert_eq!(joined.len(), 200);
    assert_eq!(joined[199], "#old-1");
    assert!(value["sitemap"].get("hideSelectors").is_none());
}

/// A value that is no list, on either side, is not guessed at: everything stays where it is.
#[test]
fn a_list_that_is_none_is_left_where_it_is() {
    for mut value in [
        json!({ "sitemap": { "hideSelectors": "#one" } }),
        json!({ "sitemap": { "hideSelectors": ["#one"] }, "capture": { "hideSelectors": "#own" } }),
        json!({ "sitemap": { "hideSelectors": ["#one"] }, "capture": "not an object" }),
    ] {
        let before = value.clone();
        join_lists(&mut value);
        assert_eq!(value, before);
    }
}

/// The project config: an old `config.json` with the sitemap list loads with the selectors in
/// `capture.hideSelectors`, quietly; `config.local.json`'s list joins the merged one.
#[test]
fn an_old_project_config_takes_the_sitemap_list_into_the_capture_list() {
    let dir = tempfile::tempdir().expect("tempdir");
    let rbrowser = dir.path().join(".rbrowser");
    std::fs::create_dir_all(&rbrowser).expect("folder");
    std::fs::write(
        rbrowser.join("config.json"),
        r##"{ "version": 1, "capture": { "hideSelectors": ["#own"] },
              "sitemap": { "hideSelectors": ["#promo"], "parallel": 2 } }"##,
    )
    .expect("config");
    std::fs::write(
        rbrowser.join("config.local.json"),
        r##"{ "sitemap": { "hideSelectors": ["#local"] } }"##,
    )
    .expect("local config");
    let loaded = crate::load_project(dir.path()).expect("loads");
    assert_eq!(
        loaded.config.capture.hide_selectors,
        Some(vec!["#own".to_owned(), "#local".to_owned()]),
        "the local list replaces the project's sitemap list, as the merge always did"
    );
    assert_eq!(loaded.config.sitemap.parallel, 2);
    let keys: Vec<&str> = loaded.warnings.iter().map(|w| w.key.as_str()).collect();
    assert_eq!(
        keys,
        [JOINED_KEY],
        "the move is named once: {:?}",
        loaded.warnings
    );
    assert_eq!(
        loaded.origins.get("capture.hideSelectors"),
        Some(&crate::Origin::Project)
    );
}

/// The origin of a moved list is the old key's file: a project that set only the old list sets
/// the capture list now, and the settings say so.
#[test]
fn a_moved_list_takes_the_old_keys_origin() {
    let dir = tempfile::tempdir().expect("tempdir");
    let rbrowser = dir.path().join(".rbrowser");
    std::fs::create_dir_all(&rbrowser).expect("folder");
    std::fs::write(
        rbrowser.join("config.json"),
        r##"{ "version": 1, "sitemap": { "hideSelectors": ["#promo"] } }"##,
    )
    .expect("config");
    let loaded = crate::load_project(dir.path()).expect("loads");
    assert_eq!(
        loaded.config.capture.hide_selectors,
        Some(vec!["#promo".to_owned()])
    );
    assert_eq!(
        loaded.origins.get("capture.hideSelectors"),
        Some(&crate::Origin::Project)
    );
    assert!(!loaded.origins.contains_key("sitemap.hideSelectors"));
}

/// A `null` capture list (the schema allows it) does not swallow the old selectors.
#[test]
fn a_null_capture_list_takes_the_old_one() {
    let mut value = json!({
        "capture": { "hideSelectors": null },
        "sitemap": { "hideSelectors": ["#old"] }
    });
    let joined = join_lists(&mut value);
    assert_eq!(
        value,
        json!({ "capture": { "hideSelectors": ["#old"] }, "sitemap": {} })
    );
    assert_eq!(
        joined,
        [Joined {
            old: "sitemap.hideSelectors".to_owned(),
            new: "capture.hideSelectors".to_owned()
        }]
    );
}

/// Saving the project file writes the moved list in place, so a person sees it in the settings
/// and can remove an entry for good; the local file keeps its own.
#[test]
fn a_save_of_the_project_file_writes_the_list_in_place() {
    let dir = tempfile::tempdir().expect("tempdir");
    let document = json!({
        "version": 1,
        "capture": { "hideSelectors": ["#own"] },
        "sitemap": { "hideSelectors": ["#promo"] }
    });
    crate::write_config_file(dir.path(), crate::ConfigFile::Project, &document).expect("write");
    let written =
        crate::read_json(&dir.path().join(".rbrowser").join("config.json")).expect("read");
    assert_eq!(
        written["capture"]["hideSelectors"],
        json!(["#own", "#promo"])
    );
    assert!(written["sitemap"].get("hideSelectors").is_none());

    let local = json!({ "sitemap": { "hideSelectors": ["#local"] } });
    crate::write_config_file(dir.path(), crate::ConfigFile::Local, &local).expect("write local");
    let written =
        crate::read_json(&dir.path().join(".rbrowser").join("config.local.json")).expect("read");
    assert_eq!(written, local);
}
