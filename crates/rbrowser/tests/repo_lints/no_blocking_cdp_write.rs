//! Guards the rule that no tokio worker blocks on the CDP pipe (RB-094-10, RB-090-35): the
//! router's `call` hands its frame to the transport on the caller's thread - a core worker - so
//! no transport writes the pipe itself. Two rules over `crates/*/src`, test files skipped:
//!
//! * every `impl CdpTransport for` is one of [`TRANSPORTS`], each with why it blocks no caller:
//!   `ThreadWriter` hands the frame to a thread of its own, the others write nothing or are test
//!   doubles. A transport that writes a pipe, a file or a socket on `send` is refused here.
//! * every Win32 `WriteFile(` call lies inside a writer thread's closure
//!   (`ThreadWriter::spawn(...)`), or in a private function that only such a closure names.
//!
//! The scan reads the code without its comments and texts (`scan::code_only`), laid out as
//! rustfmt writes it.

use std::path::PathBuf;

use crate::no_console_window::{is_fn_header, is_test_file};
use crate::scan::{calls, code_only, line_of, statement_from};
use crate::{files_with, relative, workspace_root};

/// The router's transports in the shipped and test code, by file and type, and why none of them
/// blocks the caller of `send`.
const TRANSPORTS: &[(&str, &str, &str)] = &[
    (
        "crates/rbrowser/src/cdp/writer.rs",
        "ThreadWriter",
        "hands each frame to a writer thread of its own",
    ),
    (
        "crates/rbrowser/src/cef_app/start.rs",
        "NoPipe",
        "refuses every frame and writes nothing",
    ),
    (
        "crates/rbrowser/src/cdp/fake.rs",
        "FakeBrowser",
        "the test browser (cfg(test)), answers in memory",
    ),
    (
        "crates/rbrowser/src/capture/scripted.rs",
        "Scripted",
        "a test double (cfg(test))",
    ),
    (
        "crates/rbrowser/src/sitemap/backend_fake.rs",
        "Scripted",
        "a test double (a module of backend_tests.rs)",
    ),
    (
        "crates/rbrowser/src/force_state/testing.rs",
        "Replying",
        "a test double (cfg(test))",
    ),
];

/// What a router transport is declared with.
const IMPL: &str = "impl CdpTransport for ";

/// What opens a writer thread.
const SPAWN: &str = "ThreadWriter::spawn(";

/// The blocking Win32 write.
const WRITE: &str = "WriteFile(";

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The transports `code` implements: the type and the 1-based line.
fn transports(code: &str) -> Vec<(String, usize)> {
    calls(code, IMPL)
        .into_iter()
        .map(|at| {
            let name: String = code[at + IMPL.len()..]
                .chars()
                .take_while(|c| is_ident(*c))
                .collect();
            (name, line_of(code, at))
        })
        .collect()
}

/// Where `name` is used in `code` - as a call or a value - but not where it is defined.
fn references(code: &str, name: &str) -> Vec<usize> {
    calls(code, name)
        .into_iter()
        .filter(|at| !code[at + name.len()..].starts_with(is_ident))
        .filter(|at| !code[..*at].ends_with("fn "))
        .collect()
}

/// The name of the function `header` starts.
fn fn_name(header: &str) -> Option<&str> {
    let rest = header.split("fn ").nth(1)?;
    let end = rest.find(|c: char| !is_ident(c)).unwrap_or(rest.len());
    (end > 0).then(|| &rest[..end])
}

/// The 1-based lines of the `WriteFile(` calls of `code` that may run on the caller's thread:
/// neither inside a `ThreadWriter::spawn(...)` nor in a private function that only such a call
/// names.
fn unthreaded_writes(code: &str) -> Vec<usize> {
    let spawns: Vec<(usize, usize)> = calls(code, SPAWN)
        .into_iter()
        .map(|at| (at, at + statement_from(code, at).len()))
        .collect();
    let in_spawn = |at: usize| {
        spawns
            .iter()
            .any(|(start, end)| (*start..*end).contains(&at))
    };
    let lines: Vec<&str> = code.lines().collect();
    let on_a_writer_thread = |at: usize| {
        if in_spawn(at) {
            return true;
        }
        let index = line_of(code, at) - 1;
        let Some(header) = lines[..=index].iter().rev().find(|line| is_fn_header(line)) else {
            return false;
        };
        if header.trim_start().starts_with("pub") {
            return false;
        }
        let Some(name) = fn_name(header) else {
            return false;
        };
        let uses = references(code, name);
        !uses.is_empty() && uses.iter().all(|at| in_spawn(*at))
    };
    calls(code, WRITE)
        .into_iter()
        .filter(|at| !on_a_writer_thread(*at))
        .map(|at| line_of(code, at))
        .collect()
}

#[test]
fn no_cdp_transport_writes_on_the_callers_thread() {
    let root = workspace_root();
    let mut sources: Vec<PathBuf> = Vec::new();
    for entry in std::fs::read_dir(root.join("crates")).expect("read crates") {
        files_with(
            &entry.expect("dir entry").path().join("src"),
            &[".rs"],
            &mut sources,
        );
    }
    let (mut unknown, mut seen, mut writes, mut writers) = (Vec::new(), Vec::new(), Vec::new(), 0);
    for path in sources.iter().filter(|path| !is_test_file(path)) {
        let source = std::fs::read_to_string(path).expect("read source");
        if !source.contains("CdpTransport") && !source.contains("WriteFile") {
            continue;
        }
        let relative = relative(&root, path);
        let code = code_only(&source);
        for (name, line) in transports(&code) {
            if TRANSPORTS
                .iter()
                .any(|(file, kind, _)| *file == relative && *kind == name)
            {
                seen.push((relative.clone(), name));
            } else {
                unknown.push(format!("{relative}:{line} {name}"));
            }
        }
        if !calls(&code, WRITE).is_empty() {
            writers += 1;
        }
        writes.extend(
            unthreaded_writes(&code)
                .into_iter()
                .map(|line| format!("{relative}:{line}")),
        );
    }
    assert!(
        writers > 0,
        "expected the Windows CDP pipe's WriteFile in crates/rbrowser/src/cef_app/pipe.rs"
    );
    assert!(
        unknown.is_empty(),
        "a CDP transport that is not known to block no caller - write on a thread of its own \
         (cdp::ThreadWriter), or add it to TRANSPORTS with the reason:\n{}",
        unknown.join("\n")
    );
    let stale: Vec<String> = TRANSPORTS
        .iter()
        .filter(|(file, kind, _)| {
            !seen
                .iter()
                .any(|(seen_file, seen_kind)| seen_file == file && seen_kind == kind)
        })
        .map(|(file, kind, _)| format!("{file} {kind}"))
        .collect();
    assert!(
        stale.is_empty(),
        "TRANSPORTS names a transport that is gone:\n{}",
        stale.join("\n")
    );
    assert!(
        writes.is_empty(),
        "a WriteFile that may run on a tokio worker - write on the writer thread \
         (cdp::ThreadWriter::spawn):\n{}",
        writes.join("\n")
    );
}

/// The scan itself: a write in a writer thread's closure, or in a private function only such a
/// closure names, passes; one in a function called elsewhere or in a public one does not.
#[test]
fn the_scan_finds_a_write_on_the_callers_thread() {
    let source = r#"fn write_frame(handle: usize, frame: &[u8]) -> Result<(), EngineError> {
    let ok = unsafe { WriteFile(handle as HANDLE, frame.as_ptr()) };
    Ok(())
}

pub fn connect(ends: PipeEnds) {
    let writer = ThreadWriter::spawn("write", move |frame| write_frame(ends.write, frame));
    let inline = ThreadWriter::spawn("inline", move |frame: &[u8]| {
        unsafe { WriteFile(1 as HANDLE, frame.as_ptr()) };
        Ok(())
    });
}

fn on_the_worker(frame: &[u8]) {
    unsafe { WriteFile(2 as HANDLE, frame.as_ptr()) };
}

pub fn shared(frame: &[u8]) {
    unsafe { WriteFile(3 as HANDLE, frame.as_ptr()) };
}
"#;
    assert_eq!(unthreaded_writes(&code_only(source)), vec![15, 19]);
    // `write_frame` named outside the writer thread runs on the caller's.
    let called = format!("{source}\nfn direct(frame: &[u8]) {{\n    write_frame(1, frame);\n}}\n");
    assert_eq!(unthreaded_writes(&code_only(&called)), vec![2, 15, 19]);
    // A mention in a comment or a text is no write.
    let mentioned = "// WriteFile(h)\nfn f() {\n    let _ = \"WriteFile(h)\";\n}\n";
    assert!(unthreaded_writes(&code_only(mentioned)).is_empty());
}

/// The transports of a source are found by type and line.
#[test]
fn the_scan_finds_each_transport() {
    let source = "struct PipeWriter;\n\nimpl CdpTransport for PipeWriter {\n    fn send(&self) {}\n}\n\
                  // impl CdpTransport for Commented {}\n";
    assert_eq!(
        transports(&code_only(source)),
        vec![("PipeWriter".to_owned(), 3)]
    );
}
