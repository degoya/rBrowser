use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use rb_config::trust::{TrustStore, trust_state, update_trust_store};
use rb_mcp::scripts::saved::DEFAULT_DIR;

use super::*;

const HEAD: &str = "/* { \"description\": \"Answers the views with overflow.\", \
     \"params\": { \"type\": \"object\" } } */\n";

/// The engine's parse as a fake: code with `@@` does not parse.
#[derive(Default)]
struct Parse {
    calls: AtomicUsize,
}

#[async_trait]
impl SyntaxCheck for Parse {
    async fn check(&self, code: &str) -> Result<(), String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if code.contains("@@") {
            Err("script.syntax: unexpected token (line 2)".to_owned())
        } else {
            Ok(())
        }
    }
}

/// A project with its config and an empty scripts folder, and beside it the folder of a trust
/// store that trusts nothing yet.
struct Project {
    dir: tempfile::TempDir,
    stores: tempfile::TempDir,
}

impl Project {
    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn store(&self) -> PathBuf {
        self.stores.path().join("trust.json")
    }

    /// Trusts the project in its current form, as the shell's dialog does.
    fn trust(&self) {
        let hash = trust_state(self.root(), &TrustStore::default())
            .expect("a state")
            .hash;
        update_trust_store(&self.store(), |trust| {
            trust.grant(self.root(), &hash, "2026-12-10T10:00:00Z");
        })
        .expect("writes the store");
    }

    /// The inputs of this project; `trusted` is the shell's flag.
    fn inputs(&self, enabled: bool, trusted: bool) -> Inputs {
        Inputs {
            root: Some(self.root().to_path_buf()),
            dir: DEFAULT_DIR.to_owned(),
            enabled,
            trusted,
            store: Some(self.store()),
        }
    }
}

fn project() -> Project {
    let dir = tempfile::tempdir().expect("a temporary folder");
    fs::create_dir_all(dir.path().join(DEFAULT_DIR)).expect("the folder");
    fs::write(
        dir.path().join(".rbrowser/config.json"),
        r#"{ "version": 1, "breakpoints": [{ "id": "mobile", "width": 375, "height": 812 }] }"#,
    )
    .expect("config");
    Project {
        dir,
        stores: tempfile::tempdir().expect("a temporary folder"),
    }
}

fn write(root: &Path, name: &str, text: &str) {
    fs::write(root.join(DEFAULT_DIR).join(name), text).expect("written");
}

/// Asks for the generation until it is past `after` (a give-up deadline, not a measurement).
async fn next(catalogue: &Arc<Catalogue>, inputs: &Inputs, after: u64) -> u64 {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let generation = catalogue.generation(inputs.clone());
            if generation > after {
                return generation;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("a scan ends")
}

fn offered(scripts: &SavedScripts) -> Vec<&str> {
    scripts
        .offered(|_| false)
        .into_iter()
        .map(|(entry, _)| entry.name.as_str())
        .collect()
}

fn names(scripts: &SavedScripts) -> Vec<&str> {
    scripts
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_scan_lists_the_folder_and_a_syntax_error_is_not_offered() {
    let project = project();
    let root = project.root();
    write(root, "overflow_check.js", &format!("{HEAD}return [];"));
    write(root, "broken.js", &format!("{HEAD}return @@;"));
    project.trust();
    let parse = Arc::new(Parse::default());
    let catalogue = Catalogue::new(parse.clone(), Duration::ZERO);
    let on = project.inputs(true, true);

    next(&catalogue, &on, 0).await;
    let scripts = catalogue.scripts();
    assert!(scripts.enabled && scripts.trusted);
    assert_eq!(names(&scripts), ["broken", "overflow_check"]);
    assert_eq!(
        scripts.entries[0].head.as_ref().err().map(String::as_str),
        Some("script.syntax: unexpected token (line 2)")
    );
    assert!(scripts.entries[1].head.is_ok());
    assert_eq!(parse.calls.load(Ordering::SeqCst), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_is_parsed_in_an_untrusted_workspace_or_with_code_mode_off() {
    let project = project();
    let root = project.root();
    write(root, "overflow_check.js", &format!("{HEAD}return @@;"));
    project.trust();
    let parse = Arc::new(Parse::default());
    let catalogue = Catalogue::new(parse.clone(), Duration::ZERO);

    let untrusted = project.inputs(true, false);
    let first = next(&catalogue, &untrusted, 0).await;
    assert!(!catalogue.scripts().trusted, "the shell's flag is off");
    let off = project.inputs(false, true);
    next(&catalogue, &off, first).await;
    assert!(!catalogue.scripts().enabled);
    assert_eq!(
        parse.calls.load(Ordering::SeqCst),
        0,
        "foreign code unparsed"
    );
    // The head alone reads: the entry is listed, its status says why it is not offered.
    assert!(catalogue.scripts().entries[0].head.is_ok());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_added_changed_or_removed_is_a_new_generation_and_nothing_else_is() {
    let project = project();
    let root = project.root();
    project.trust();
    let catalogue = Catalogue::new(Arc::new(Parse::default()), Duration::ZERO);
    let on = project.inputs(true, true);
    let empty = next(&catalogue, &on, 0).await;
    assert!(catalogue.scripts().entries.is_empty());

    write(root, "a.js", &format!("{HEAD}return 1;"));
    let added = next(&catalogue, &on, empty).await;
    assert_eq!(names(&catalogue.scripts()), ["a"]);

    write(root, "a.js", &format!("{HEAD}return 12;"));
    let changed = next(&catalogue, &on, added).await;

    fs::remove_file(root.join(DEFAULT_DIR).join("a.js")).expect("removed");
    let removed = next(&catalogue, &on, changed).await;
    assert!(catalogue.scripts().entries.is_empty());

    // Unchanged: the same generation however often it is asked.
    for _ in 0..3 {
        assert_eq!(catalogue.generation(on.clone()), removed);
    }
}

#[test]
fn without_a_runtime_nothing_is_scanned() {
    let project = project();
    let catalogue = Catalogue::new(Arc::new(Parse::default()), Duration::ZERO);
    assert_eq!(catalogue.generation(project.inputs(true, true)), 0);
    assert_eq!(catalogue.scripts(), SavedScripts::default());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_a_project_or_with_a_bad_folder_there_are_no_scripts() {
    let project = project();
    write(project.root(), "a.js", &format!("{HEAD}return 1;"));
    project.trust();
    let catalogue = Catalogue::new(Arc::new(Parse::default()), Duration::ZERO);
    let none = Inputs {
        root: None,
        ..project.inputs(true, true)
    };
    let first = next(&catalogue, &none, 0).await;
    assert!(catalogue.scripts().entries.is_empty());
    let bad = Inputs {
        dir: ".rbrowser/flows".to_owned(),
        ..project.inputs(true, true)
    };
    next(&catalogue, &bad, first).await;
    assert!(catalogue.scripts().entries.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_pulled_in_beside_the_trusted_ones_is_not_offered_until_trusted_again() {
    let project = project();
    let root = project.root();
    write(root, "a.js", &format!("{HEAD}return 1;"));
    project.trust();
    let parse = Arc::new(Parse::default());
    let catalogue = Catalogue::new(parse.clone(), Duration::ZERO);
    // The shell's flag stays on: a pull changes no config, so nothing refreshes it.
    let on = project.inputs(true, true);
    let first = next(&catalogue, &on, 0).await;
    assert_eq!(offered(&catalogue.scripts()), ["a"]);
    assert_eq!(parse.calls.load(Ordering::SeqCst), 1);

    write(root, "b.js", &format!("{HEAD}return 2;"));
    let pulled = next(&catalogue, &on, first).await;
    let scripts = catalogue.scripts();
    assert!(!scripts.trusted, "the store does not cover the new file");
    assert!(
        offered(&scripts).is_empty(),
        "nothing of the untrusted form is offered"
    );
    assert_eq!(names(&scripts), ["a", "b"]);
    assert_eq!(
        parse.calls.load(Ordering::SeqCst),
        1,
        "foreign code unparsed"
    );

    // A person trusts the new form: the store changed, so the catalogue scans again.
    project.trust();
    next(&catalogue, &on, pulled).await;
    let scripts = catalogue.scripts();
    assert!(scripts.trusted);
    assert_eq!(offered(&scripts), ["a", "b"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_a_store_nothing_is_offered_whatever_the_shell_says() {
    let project = project();
    write(project.root(), "a.js", &format!("{HEAD}return 1;"));
    let catalogue = Catalogue::new(Arc::new(Parse::default()), Duration::ZERO);
    let none = Inputs {
        store: None,
        ..project.inputs(true, true)
    };
    next(&catalogue, &none, 0).await;
    assert!(!catalogue.scripts().trusted);
    assert!(offered(&catalogue.scripts()).is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn settled_answers_the_generation_after_the_scan_it_started() {
    let project = project();
    write(project.root(), "a.js", &format!("{HEAD}return 1;"));
    project.trust();
    let catalogue = Catalogue::new(Arc::new(Parse::default()), Duration::ZERO);
    let on = project.inputs(true, true);
    // The first look starts the first scan: settled waits for its end, so the list is there.
    let first = catalogue.settled(on.clone(), Duration::from_secs(10)).await;
    assert!(first > 0);
    assert_eq!(names(&catalogue.scripts()), ["a"]);

    write(project.root(), "b.js", &format!("{HEAD}return 2;"));
    let second = catalogue.settled(on.clone(), Duration::from_secs(10)).await;
    assert!(second > first);
    assert_eq!(names(&catalogue.scripts()), ["a", "b"]);

    // Nothing changed: no scan, the same generation at once.
    assert_eq!(catalogue.settled(on, Duration::from_secs(10)).await, second);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn waiting_for_the_scan_never_looks_at_the_folder() {
    let project = project();
    write(project.root(), "a.js", &format!("{HEAD}return 1;"));
    project.trust();
    let catalogue = Catalogue::new(Arc::new(Parse::default()), Duration::ZERO);
    let on = project.inputs(true, true);
    let first = catalogue.settled(on.clone(), Duration::from_secs(10)).await;

    // The async side only waits: a file added is not seen, no scan starts.
    write(project.root(), "b.js", &format!("{HEAD}return 2;"));
    assert_eq!(
        catalogue.after_scan(first, Duration::from_secs(10)).await,
        first
    );
    assert_eq!(names(&catalogue.scripts()), ["a"]);
    // The look - on the blocking pool - sees it.
    let second = catalogue.settled(on, Duration::from_secs(10)).await;
    assert!(second > first);
    assert_eq!(names(&catalogue.scripts()), ["a", "b"]);
}

#[tokio::test]
async fn settled_works_on_a_runtime_of_one_thread() {
    let project = project();
    write(project.root(), "a.js", &format!("{HEAD}return 1;"));
    project.trust();
    let catalogue = Catalogue::new(Arc::new(Parse::default()), Duration::ZERO);
    let first = catalogue
        .settled(project.inputs(true, true), Duration::from_secs(10))
        .await;
    assert!(first > 0);
    assert_eq!(names(&catalogue.scripts()), ["a"]);
}
