//! `project-read` below `.rbrowser/out/` (security review RB-090-06, S3): the plugin's own folder
//! reads, another one only through a glob that names `.rbrowser/out/`, the login states in
//! `out/state/` never - in no spelling and by no glob.

use std::path::Path;
use std::sync::Arc;

use rb_plugin_types::codes;

use super::PluginContext;
use crate::manifest::Grants;
use crate::test_support::ScriptedServices;

fn context(table: &str, root: &Path) -> PluginContext {
    let grants = Grants::parse(&toml::from_str(table).expect("toml")).expect("grants");
    PluginContext::new(
        "sample",
        "1.0.0",
        grants,
        Arc::new(ScriptedServices::default()),
    )
    .with_project(Some(root.to_path_buf()))
}

/// A project with a login state, another plugin's output, a screenshot and the plugin's own state.
fn project() -> tempfile::TempDir {
    let project = tempfile::tempdir().expect("tempdir");
    let out = project.path().join(".rbrowser/out");
    for (path, bytes) in [
        ("state/default.json", &b"{\"cookies\":[\"sid\"]}"[..]),
        ("other/report.json", &b"{\"other\":1}"[..]),
        ("screenshots/shot.png", &b"png"[..]),
        ("sample/state.json", &b"{\"own\":1}"[..]),
    ] {
        let file = out.join(path);
        std::fs::create_dir_all(file.parent().expect("parent")).expect("folder");
        std::fs::write(file, bytes).expect("write");
    }
    std::fs::write(project.path().join(".rbrowser/config.json"), b"{}").expect("write");
    project
}

const EVERY_GLOB: &str = "project-read = { globs = [\".rbrowser/out/**\", \
                          \".rbrowser/out/state/*.json\", \"**/*.json\", \".rbrowser/**\"] }";

#[tokio::test]
async fn the_login_states_are_never_read_with_or_without_a_glob() {
    let project = project();
    for table in ["project-read = true", EVERY_GLOB] {
        let plugin = context(table, project.path());
        for path in [
            ".rbrowser/out/state/default.json",
            ".rbrowser/out/State/default.json",
            ".RBROWSER/OUT/STATE/default.json",
            ".rbrowser/out/ſtate/default.json",
        ] {
            let refused = plugin.project_read(path).await.expect_err(path);
            assert_eq!(
                refused.code(),
                Some(codes::PATH_NOT_GRANTED),
                "{table}: {path}"
            );
            let refused = plugin.project_read_range(path, 0, 8).await.expect_err(path);
            assert_eq!(
                refused.code(),
                Some(codes::PATH_NOT_GRANTED),
                "{table}: {path}"
            );
        }
        // Its 8.3 name is no way in either.
        let refused = plugin
            .project_read(".rbrowser/out/STATE~1/default.json")
            .await
            .expect_err("short name");
        assert_eq!(refused.code(), Some(codes::PATH_OUTSIDE));
        let refused = plugin
            .project_list(".rbrowser/out/state")
            .await
            .expect_err("listed");
        assert_eq!(refused.code(), Some(codes::PATH_NOT_GRANTED), "{table}");
        let names = plugin.project_list(".rbrowser/out").await.expect("listed");
        assert!(!names.contains(&"state/".to_owned()), "{table}: {names:?}");
    }
}

#[tokio::test]
async fn another_plugins_out_folder_reads_only_through_a_glob_naming_it() {
    let project = project();
    for table in [
        "project-read = true",
        "project-read = { globs = [\"**/*.json\", \".rbrowser/**\"] }",
    ] {
        let plugin = context(table, project.path());
        let refused = plugin
            .project_read(".rbrowser/out/other/report.json")
            .await
            .expect_err("another plugin's");
        assert_eq!(refused.code(), Some(codes::PATH_NOT_GRANTED), "{table}");
        let names = plugin.project_list(".rbrowser/out").await.expect("listed");
        assert_eq!(names, vec!["sample/".to_owned()], "{table}");
        let refused = plugin
            .project_list(".rbrowser/out/other")
            .await
            .expect_err("not listed");
        assert_eq!(refused.code(), Some(codes::PATH_NOT_GRANTED), "{table}");
    }
    let named = context(
        "project-read = { globs = [\".rbrowser/out/other/*.json\"] }",
        project.path(),
    );
    assert_eq!(
        named
            .project_read(".rbrowser/out/other/report.json")
            .await
            .expect("named"),
        b"{\"other\":1}"
    );
    let refused = named
        .project_read(".rbrowser/out/screenshots/shot.png")
        .await
        .expect_err("not named");
    assert_eq!(refused.code(), Some(codes::PATH_NOT_GRANTED));
    let mut names = named.project_list(".rbrowser/out").await.expect("listed");
    names.sort();
    assert_eq!(names, vec!["other/".to_owned(), "sample/".to_owned()]);
    // The screenshot editor's glob: every image below `.rbrowser/out/`, never a login state.
    let images = context(
        "project-read = { globs = [\".rbrowser/out/**/*.png\"] }",
        project.path(),
    );
    assert_eq!(
        images
            .project_read(".rbrowser/out/screenshots/shot.png")
            .await
            .expect("an image"),
        b"png"
    );
    assert_eq!(
        images
            .project_list(".rbrowser/out/screenshots")
            .await
            .expect("listed"),
        vec!["shot.png".to_owned()]
    );
}

#[tokio::test]
async fn the_own_out_folder_and_the_rest_of_the_config_folder_still_read() {
    let project = project();
    let plugin = context("project-read = true", project.path());
    assert_eq!(
        plugin
            .project_read(".rbrowser/out/sample/state.json")
            .await
            .expect("its own"),
        b"{\"own\":1}"
    );
    assert_eq!(
        plugin
            .project_read(".rbrowser/config.json")
            .await
            .expect("config"),
        b"{}"
    );
    assert_eq!(
        plugin
            .project_list(".rbrowser/out/sample")
            .await
            .expect("listed"),
        vec!["state.json".to_owned()]
    );
    let names = plugin.project_list(".rbrowser").await.expect("listed");
    assert!(names.contains(&"out/".to_owned()), "{names:?}");
}
