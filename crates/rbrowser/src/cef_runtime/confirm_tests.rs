use super::*;

const HASH: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

#[test]
fn the_sha256_of_a_file_is_lower_case_hex() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("libcef.dll");
    std::fs::write(&file, "abc").expect("file");
    assert_eq!(sha256_of(&file).expect("hashed"), HASH);
    assert!(sha256_of(&dir.path().join("missing.dll")).is_err());
}

#[test]
fn a_confirmation_covers_its_folder_and_its_manifest_only() {
    let manifest = "11".repeat(32);
    let confirmed = Confirmation::new(r"C:\cef\build", HASH, &manifest);
    assert!(confirmed.covers(r"C:\cef\build", &manifest));
    assert!(confirmed.covers(r"C:\cef\build", &manifest.to_uppercase()));
    // Any changed file of the runtime is no longer confirmed.
    assert!(!confirmed.covers(r"C:\cef\build", &"12".repeat(32)));
    assert!(!confirmed.covers(r"C:\cef\other", &manifest));
    assert!(!confirmed.covers("", &manifest));
    assert!(confirmed.shows(r"C:\cef\build", HASH));
    assert!(!confirmed.shows(r"C:\cef\build", &HASH.replace("ba78", "ba79")));
    // A confirmation of an rBrowser before the manifest confirms nothing.
    let old = Confirmation::new(r"C:\cef\build", HASH, "");
    assert!(!old.names(r"C:\cef\build"));
}

#[test]
fn a_folder_is_the_same_with_or_without_its_last_separator() {
    assert!(same_folder_on(true, r"C:\cef\build\", r"C:/cef/build"));
    assert!(same_folder_on(true, r"C:\CEF\Build", r"c:\cef\build"));
    assert!(!same_folder_on(false, "/cef/Build", "/cef/build"));
    assert!(same_folder_on(false, "/cef/build/", " /cef/build"));
    assert!(!same_folder_on(true, r"C:\cef\build", r"C:\cef\build2"));
}

#[test]
fn the_confirmation_is_kept_in_the_local_folder() {
    let dir = tempfile::tempdir().expect("temp dir");
    let base = dir.path().join("cef-runtime");
    assert_eq!(load(&base), None);
    let confirmed = Confirmation::new(r"C:\cef\build", HASH, &"11".repeat(32));
    save(&base, &confirmed).expect("saved");
    assert_eq!(load(&base), Some(confirmed));
    std::fs::write(base.join(FILE), "not json").expect("file");
    assert_eq!(load(&base), None, "an unreadable file confirms nothing");
}

#[test]
fn the_hash_cache_reads_a_changed_file_again() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("libcef.dll");
    std::fs::write(&file, "abc").expect("file");
    assert_eq!(sha256_cached(&file).expect("hashed"), HASH);
    std::fs::write(&file, "abcd").expect("file");
    assert_ne!(sha256_cached(&file).expect("hashed again"), HASH);
}
