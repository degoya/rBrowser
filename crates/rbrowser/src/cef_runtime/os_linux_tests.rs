use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use super::*;
use crate::cef_runtime::check::check;
use crate::cef_runtime::confirm::sha256_of;
use crate::cef_runtime::copy::{MARKER, read_marker, runtime_items};
use crate::cef_runtime::layout::LINUX;
use crate::cef_runtime::sync::{digest, entries};
use crate::cef_runtime::test_support::{PINNED, header, write, write_bytes};
use crate::sandbox_linux::{Helper, Probe};

/// The manifest digest of `distribution`'s runtime as it is now: what the person confirmed.
fn confirmed(distribution: &Distribution) -> String {
    let items = runtime_items(distribution, &LINUX).expect("the runtime's files");
    digest(&entries(&items, &[], &sha256_of).expect("hashed"))
}

/// The first bytes of an ELF file: `class` (1: 32-bit, 2: 64-bit), `data` (1: little-, 2:
/// big-endian) and `machine` (`e_machine`), a shared library (`ET_DYN`).
fn elf(class: u8, data: u8, machine: u16) -> Vec<u8> {
    let mut bytes = vec![0_u8; 64];
    bytes[..4].copy_from_slice(b"\x7fELF");
    bytes[4] = class;
    bytes[5] = data;
    bytes[6] = 1;
    let (kind, machine) = if data == 2 {
        (3_u16.to_be_bytes(), machine.to_be_bytes())
    } else {
        (3_u16.to_le_bytes(), machine.to_le_bytes())
    };
    bytes[16..18].copy_from_slice(&kind);
    bytes[18..20].copy_from_slice(&machine);
    bytes
}

fn x86_64() -> Vec<u8> {
    elf(2, 1, 62)
}

/// A Linux distribution as `automate-git.py` makes it: the binaries in `Release/` (with the
/// setuid helper and ANGLE's libraries), the data and the language packs in `Resources/`.
fn distribution(root: &Path) {
    write(&root.join("include/cef_version.h"), &header(PINNED));
    for file in LINUX.required {
        let folder = if file.ends_with(".pak") || *file == "icudtl.dat" {
            "Resources"
        } else {
            "Release"
        };
        write(&root.join(folder).join(file), file);
    }
    write_bytes(&root.join("Release/libcef.so"), &x86_64());
    for file in ["chrome-sandbox", "libEGL.so", "libGLESv2.so", "cefsimple"] {
        write(&root.join("Release").join(file), file);
    }
    write(&root.join("Resources/locales/de.pak"), "de");
}

/// An installation: the program, its crash reporter's settings, and what the copy finds through
/// its marker instead (the bundled runtime, the MCP bridge, the shell).
fn installation(dir: &Path) -> PathBuf {
    for file in [
        "rbrowser",
        "crash_reporter.cfg",
        "rbrowser-mcp",
        "libcef.so",
        "chrome-sandbox",
    ] {
        write(&dir.join(file), &format!("installed {file}"));
    }
    write(&dir.join("ui/index.html"), "<html>");
    dir.join("rbrowser")
}

/// A checked distribution, an installation and the base of the copies, in `temp`.
fn setup(temp: &Path) -> (Distribution, PathBuf, PathBuf) {
    distribution(&temp.join("cef"));
    let program = installation(&temp.join("install"));
    let checked = check(&temp.join("cef"), PINNED, Platform::Linux).expect("a distribution");
    (checked, program, temp.join("local/cef-runtime"))
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).expect("metadata").permissions().mode() & 0o7777
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).expect("readable")
}

#[test]
fn the_platform_is_linux_on_x86_64() {
    assert_eq!(
        platform(),
        cfg!(target_arch = "x86_64").then_some(Platform::Linux)
    );
}

#[test]
fn the_elf_header_names_the_machine() {
    assert_eq!(machine(&x86_64()), Some(Machine::X86_64));
    assert_eq!(machine(&elf(2, 1, 183)), Some(Machine::Aarch64));
    assert_eq!(
        machine(&elf(1, 1, 3)),
        Some(Machine::Other { bits: 32, code: 3 })
    );
    assert_eq!(
        machine(&elf(1, 1, 62)),
        Some(Machine::Other { bits: 32, code: 62 }),
        "the x32 ABI is no x86-64 library"
    );
    assert_eq!(
        machine(&elf(2, 2, 62)),
        Some(Machine::Other { bits: 64, code: 62 }),
        "big-endian is no x86-64 library"
    );
}

#[test]
fn what_is_no_elf_has_no_machine() {
    assert_eq!(machine(b""), None);
    assert_eq!(machine(&x86_64()[..19]), None, "cut short");
    assert_eq!(machine(b"MZ\x90\x00 a Windows library, no ELF"), None);
    let mut no_class = x86_64();
    no_class[4] = 0;
    assert_eq!(machine(&no_class), None);
    let mut no_order = x86_64();
    no_order[5] = 3;
    assert_eq!(machine(&no_order), None);
}

#[test]
fn the_machines_have_names() {
    assert_eq!(Machine::X86_64.name(), "x86-64");
    assert_eq!(Machine::Aarch64.name(), "aarch64");
    assert_eq!(
        Machine::Other { bits: 32, code: 3 }.name(),
        "ELF machine 3 (32-bit)"
    );
}

#[test]
fn only_an_x86_64_library_passes() {
    let temp = tempfile::tempdir().expect("temp");
    let library = temp.path().join("libcef.so");
    write_bytes(&library, &x86_64());
    assert!(check_library(&library).is_ok());

    write_bytes(&library, &elf(2, 1, 183));
    let error = check_library(&library).expect_err("an arm64 library");
    assert_eq!(error.kind(), io::ErrorKind::Unsupported);
    assert!(error.to_string().contains("aarch64"), "{error}");
    assert!(error.to_string().contains("x86-64"), "{error}");

    write(&library, "no ELF");
    let error = check_library(&library).expect_err("no library");
    assert!(error.to_string().contains("no ELF"), "{error}");

    assert!(check_library(&temp.path().join("missing.so")).is_err());
}

fn probe(userns: Option<&str>, max: Option<&str>, apparmor: Option<&str>) -> Probe {
    Probe {
        unprivileged_userns_clone: userns.map(str::to_owned),
        max_user_namespaces: max.map(str::to_owned),
        apparmor_restrict_unprivileged_userns: apparmor.map(str::to_owned),
        // The installation's setuid helper never serves the copy.
        helper: Helper::Setuid,
    }
}

#[test]
fn user_namespaces_the_kernel_allows_let_the_copy_start() {
    for (userns, max, apparmor) in [
        (None, Some("63432\n"), None),
        (Some("1\n"), Some("63432\n"), None),
        (None, Some("63432"), Some("0\n")),
        (Some("1"), Some("1"), Some("0")),
    ] {
        assert_eq!(
            namespaces(&probe(userns, max, apparmor)),
            Ok(()),
            "{userns:?} {max:?} {apparmor:?}"
        );
    }
}

#[test]
fn without_user_namespaces_the_copy_does_not_start() {
    assert_eq!(
        namespaces(&probe(None, Some("63432\n"), Some("1\n"))),
        Err(Blocked::AppArmor),
        "Ubuntu 24.04's default"
    );
    assert_eq!(
        namespaces(&probe(Some("0\n"), Some("63432\n"), None)),
        Err(Blocked::DebianSwitch),
        "Debian's switch off"
    );
    for max in [None, Some("0\n"), Some(""), Some("many")] {
        assert_eq!(
            namespaces(&probe(None, max, None)),
            Err(Blocked::NoNamespaces),
            "{max:?}"
        );
    }
    assert_eq!(
        namespaces(&probe(Some("2"), Some("10"), None)),
        Err(Blocked::DebianSwitch),
        "only a clear 1 turns Debian's switch on"
    );
    assert_eq!(
        namespaces(&probe(None, Some("10"), Some("2"))),
        Err(Blocked::AppArmor),
        "only a clear 0 lifts the restriction"
    );
}

#[test]
fn a_blocked_sandbox_names_the_switch() {
    assert!(
        Blocked::AppArmor
            .text()
            .contains("kernel.apparmor_restrict_unprivileged_userns")
    );
    assert!(
        Blocked::DebianSwitch
            .text()
            .contains("kernel.unprivileged_userns_clone")
    );
    assert!(
        Blocked::NoNamespaces
            .text()
            .contains("user.max_user_namespaces")
    );
    for blocked in [
        Blocked::AppArmor,
        Blocked::DebianSwitch,
        Blocked::NoNamespaces,
    ] {
        assert!(blocked.text().contains("sandbox"), "{blocked:?}");
        assert_eq!(blocked.error().kind(), io::ErrorKind::Unsupported);
    }
}

#[test]
fn programs_and_libraries_are_executable_the_rest_is_not() {
    for file in [
        "rbrowser",
        "libcef.so",
        "libEGL.so",
        "libvk_swiftshader.so",
        "libvulkan.so.1",
    ] {
        assert_eq!(mode_for(Path::new(file)), 0o755, "{file}");
    }
    for file in [
        "resources.pak",
        "icudtl.dat",
        "v8_context_snapshot.bin",
        "vk_swiftshader_icd.json",
        "crash_reporter.cfg",
        "locales/en-US.pak",
        "chrome-sandbox",
        "rbrowser.so.txt",
    ] {
        assert_eq!(mode_for(Path::new(file)), 0o644, "{file}");
    }
}

#[test]
fn the_layout_never_copies_the_setuid_helper() {
    assert!(!LINUX.required.contains(&"chrome-sandbox"));
    assert!(!LINUX.optional.contains(&"chrome-sandbox"));
    assert_eq!(LINUX.program_files.first(), Some(&"rbrowser"));
    assert_eq!(LINUX.copy_exe, "rbrowser");
}

#[test]
fn the_copy_takes_the_runtime_and_the_program() {
    let temp = tempfile::tempdir().expect("temp");
    let (distribution, program, base) = setup(temp.path());
    let manifest = confirmed(&distribution);
    let synced = copy_runtime(&distribution, &manifest, &program, &base).expect("copied");
    let target = synced.exe.parent().expect("folder").to_path_buf();
    assert_eq!(target.parent(), Some(base.as_path()));
    assert_eq!(synced.exe.file_name(), Some("rbrowser".as_ref()));
    assert_eq!(read(&synced.exe), "installed rbrowser");
    assert_eq!(
        read(&target.join("crash_reporter.cfg")),
        "installed crash_reporter.cfg"
    );
    assert_eq!(
        fs::read(target.join("libcef.so")).expect("library"),
        x86_64(),
        "the person's library, not the installation's"
    );
    for file in [
        "libvulkan.so.1",
        "libvk_swiftshader.so",
        "libEGL.so",
        "libGLESv2.so",
        "vk_swiftshader_icd.json",
        "icudtl.dat",
        "resources.pak",
        "v8_context_snapshot.bin",
        "locales/en-US.pak",
        "locales/de.pak",
    ] {
        assert!(target.join(file).is_file(), "{file}");
    }
    for file in ["chrome-sandbox", "rbrowser-mcp", "cefsimple", "ui"] {
        assert!(!target.join(file).exists(), "{file} is not copied");
    }
    let marker = read_marker(&target).expect("a marker");
    assert_eq!(marker.program, program);
    assert!(target.join(MARKER).is_file());
    assert_eq!(
        copy_runtime(&distribution, &manifest, &program, &base)
            .expect("again")
            .copied,
        0,
        "up to date"
    );
}

#[test]
fn a_planted_library_never_travels() {
    let temp = tempfile::tempdir().expect("temp");
    let (distribution, program, base) = setup(temp.path());
    write(&temp.path().join("cef/Release/libplanted.so"), "planted");
    let manifest = confirmed(&distribution);
    let synced = copy_runtime(&distribution, &manifest, &program, &base).expect("copied");
    assert!(!synced.exe.with_file_name("libplanted.so").exists());
}

#[test]
fn the_copy_sets_its_modes_and_never_setuid() {
    let temp = tempfile::tempdir().expect("temp");
    let (distribution, program, base) = setup(temp.path());
    fs::set_permissions(&distribution.library, fs::Permissions::from_mode(0o4775))
        .expect("setuid source");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o6755)).expect("setuid program");
    let pak = distribution.locate("resources.pak").expect("a pak");
    fs::set_permissions(&pak, fs::Permissions::from_mode(0o777)).expect("loose pak");
    let manifest = confirmed(&distribution);
    let synced = copy_runtime(&distribution, &manifest, &program, &base).expect("copied");
    let target = synced.exe.parent().expect("folder");
    assert_eq!(mode(&synced.exe), 0o755);
    assert_eq!(mode(&target.join("libcef.so")), 0o755);
    assert_eq!(mode(&target.join("libvulkan.so.1")), 0o755);
    assert_eq!(mode(&target.join("resources.pak")), 0o644);
    assert_eq!(mode(&target.join("locales/en-US.pak")), 0o644);
}

#[test]
fn an_update_makes_a_new_copy_and_a_running_one_keeps_its_files() {
    let temp = tempfile::tempdir().expect("temp");
    let (distribution, program, base) = setup(temp.path());
    let manifest = confirmed(&distribution);
    let synced = copy_runtime(&distribution, &manifest, &program, &base).expect("copied");
    let before = fs::metadata(&synced.exe).expect("metadata").ino();
    // A running copy holds its program open; an update of the installation must not touch it.
    let mut running = fs::File::open(&synced.exe).expect("open");
    write(&program, "installed rbrowser, updated");
    let again = copy_runtime(&distribution, &manifest, &program, &base).expect("again");
    assert!(again.copied > 0);
    assert_eq!(read(&again.exe), "installed rbrowser, updated");
    assert_ne!(fs::metadata(&again.exe).expect("metadata").ino(), before);
    let mut old = String::new();
    running.read_to_string(&mut old).expect("still readable");
    assert_eq!(old, "installed rbrowser");
}

#[test]
fn an_installation_without_its_program_is_no_copy() {
    let temp = tempfile::tempdir().expect("temp");
    let (distribution, program, base) = setup(temp.path());
    let manifest = confirmed(&distribution);
    fs::remove_file(&program).expect("removed");
    let error = copy_runtime(&distribution, &manifest, &program, &base).expect_err("no program");
    assert!(
        matches!(&error, SyncError::Io(error) if error.kind() == io::ErrorKind::NotFound),
        "{error:?}"
    );
}

#[test]
fn a_copy_that_cannot_run_returns_the_error() {
    let temp = tempfile::tempdir().expect("temp");
    let mut command = Command::new(temp.path().join("rbrowser"));
    let error = relaunch(&mut command).expect_err("nothing to run");
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
}
