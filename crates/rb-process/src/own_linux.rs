//! The processes of [`super::processes_in`] on Linux, read from `/proc`: the program behind
//! `exe`, the parent from `stat`, the arguments from `cmdline`. A process that ends while it is
//! read, or another user's, is left out. Nothing is ended here: Chromium's children on Linux
//! end with their browser by themselves.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// One process as read.
pub struct Raw {
    pub pid: u32,
    pub parent: u32,
    pub image: PathBuf,
    pub command_line: String,
}

/// Whether a process is ended here.
pub const CAN_END: bool = false;

/// Every process `/proc` lets this one read whose program is `inside`.
pub fn list(inside: &dyn Fn(&Path) -> bool) -> io::Result<Vec<Raw>> {
    let mut found = Vec::new();
    for entry in fs::read_dir("/proc")? {
        let Ok(entry) = entry else {
            continue;
        };
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        let dir = entry.path();
        let Ok(image) = fs::read_link(dir.join("exe")) else {
            continue;
        };
        if !inside(&image) {
            continue;
        }
        let Some(parent) = fs::read_to_string(dir.join("stat"))
            .ok()
            .and_then(|stat| parent_of(&stat))
        else {
            continue;
        };
        let command_line = fs::read(dir.join("cmdline"))
            .map(|raw| command_line(&raw))
            .unwrap_or_default();
        found.push(Raw {
            pid,
            parent,
            image,
            command_line,
        });
    }
    Ok(found)
}

/// The parent's id in a `/proc/<pid>/stat` line: the second field after the program's name,
/// which is in parentheses and may hold spaces and parentheses itself.
pub fn parent_of(stat: &str) -> Option<u32> {
    let (_, rest) = stat.rsplit_once(')')?;
    rest.split_whitespace().nth(1)?.parse().ok()
}

/// `/proc/<pid>/cmdline` (arguments ending in NUL) as one line as Windows writes it: an argument
/// with whitespace in double quotes.
pub fn command_line(raw: &[u8]) -> String {
    String::from_utf8_lossy(raw)
        .split('\0')
        .filter(|arg| !arg.is_empty())
        .map(|arg| {
            if arg.chars().any(char::is_whitespace) {
                format!("\"{arg}\"")
            } else {
                arg.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Linux ends nothing here.
pub fn end(_pid: u32, _image: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Chromium's children end with their browser on Linux",
    ))
}
