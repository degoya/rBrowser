//! The process listing on Windows (RB-099-32): this test process is found with its program and
//! command line, and a process is ended only while its id still names the program it was listed
//! with. Runs natively on Windows only. The ten seconds are a give-up deadline, not a
//! measurement: `ping` runs 60 s.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::*;
use crate::NoConsoleWindow as _;

/// How long a test waits for a child that should end at once.
const GIVE_UP: Duration = Duration::from_secs(10);

#[test]
fn this_process_is_listed_with_its_program_and_command_line() {
    let exe = std::env::current_exe().expect("the test's program");
    let own = list(&|_| true)
        .expect("the listing")
        .into_iter()
        .find(|raw| raw.pid == std::process::id())
        .expect("this process is listed");
    assert!(own.image.as_os_str().eq_ignore_ascii_case(exe.as_os_str()));
    assert!(own.parent > 0);
    let program = exe
        .file_name()
        .expect("a name")
        .to_string_lossy()
        .to_lowercase();
    assert!(
        own.command_line.to_lowercase().contains(&program),
        "{}",
        own.command_line
    );
}

#[test]
fn a_process_is_ended_only_while_it_runs_the_program_it_was_listed_with() {
    let mut child = Command::new("ping.exe")
        .args(["-n", "60", "127.0.0.1"])
        .stdout(Stdio::null())
        .no_console_window()
        .spawn()
        .expect("ping starts");
    let pid = child.id();
    let listed = list(&|_| true)
        .expect("the listing")
        .into_iter()
        .find(|raw| raw.pid == pid)
        .expect("the child is listed");
    assert_eq!(listed.parent, std::process::id());
    assert!(
        end(pid, Path::new(r"C:\not\the\program.exe")).is_err(),
        "another program is never ended"
    );
    assert!(
        child.try_wait().expect("a state").is_none(),
        "it still runs"
    );
    end(pid, &listed.image).expect("the child is ended");
    let until = Instant::now() + GIVE_UP;
    while child.try_wait().expect("a state").is_none() {
        assert!(Instant::now() < until, "the child ended");
        std::thread::sleep(Duration::from_millis(50));
    }
}
