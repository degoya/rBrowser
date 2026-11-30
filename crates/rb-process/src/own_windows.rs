//! The processes of [`super::processes_in`] on Windows: a Toolhelp snapshot gives each id and
//! its parent, the process handle (`PROCESS_QUERY_LIMITED_INFORMATION`, which a sandboxed CEF
//! child and another program of the same user grant) its program (`QueryFullProcessImageNameW`)
//! and its command line (`NtQueryInformationProcess` with `ProcessCommandLineInformation`,
//! Windows 8.1 and later). [`end`] ends one process after checking that its id still names the
//! same program. Win32 has no safe wrapper for these calls, so this file carries the unsafe
//! blocks, each with its SAFETY note.

use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt as _;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use windows_sys::Wdk::System::Threading::{
    NtQueryInformationProcess, ProcessCommandLineInformation,
};
use windows_sys::Win32::Foundation::{
    INVALID_HANDLE_VALUE, STATUS_INFO_LENGTH_MISMATCH, UNICODE_STRING,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    QueryFullProcessImageNameW, TerminateProcess,
};

/// The exit code of a process [`end`] ends.
const ENDED: u32 = 1;
/// The longest command line read: Windows' limit is 32767 characters.
const MAX_COMMAND_LINE_BYTES: u32 = 64 * 1024;

/// One process as read.
pub struct Raw {
    pub pid: u32,
    pub parent: u32,
    pub image: PathBuf,
    pub command_line: String,
}

/// `size_of::<T>()` as the `u32` the API takes.
fn size_u32<T>() -> u32 {
    u32::try_from(size_of::<T>()).expect("a Toolhelp entry is a few hundred bytes")
}

/// Whether a process is ended here.
pub const CAN_END: bool = true;

/// Every process whose program is `inside` and whose handle this one may open; the command line
/// is read only for those.
#[allow(unsafe_code, reason = "the Toolhelp API has no safe wrapper")]
pub fn list(inside: &dyn Fn(&Path) -> bool) -> io::Result<Vec<Raw>> {
    // SAFETY: no pointer arguments; the handle is checked and owned by `OwnedHandle` below.
    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if raw == INVALID_HANDLE_VALUE || raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `raw` is the open snapshot just made, owned by nothing else, closed once.
    let snapshot = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_u32::<PROCESSENTRY32W>(),
        ..PROCESSENTRY32W::default()
    };
    let mut ids = Vec::new();
    // SAFETY: an open snapshot handle and an entry with its size set, both outliving the call.
    let mut more = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) } != 0;
    while more {
        ids.push((entry.th32ProcessID, entry.th32ParentProcessID));
        // SAFETY: as for Process32FirstW.
        more = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) } != 0;
    }
    Ok(ids
        .into_iter()
        .filter(|(pid, _)| *pid != 0)
        .filter_map(|(pid, parent)| {
            let process = open(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
            let image = image_of(&process)?;
            inside(&image).then(|| Raw {
                pid,
                parent,
                command_line: command_line_of(&process).unwrap_or_default(),
                image,
            })
        })
        .collect())
}

/// Ends the process `pid` when it still runs `image` (its id may name another program by now).
#[allow(unsafe_code, reason = "TerminateProcess has no safe wrapper")]
pub fn end(pid: u32, image: &Path) -> io::Result<()> {
    let process = open(pid, PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION)
        .ok_or_else(io::Error::last_os_error)?;
    let now = image_of(&process).ok_or_else(|| io::Error::other("its program cannot be read"))?;
    if !now.as_os_str().eq_ignore_ascii_case(image.as_os_str()) {
        return Err(io::Error::other("the id names another program now"));
    }
    // SAFETY: `process` is open with PROCESS_TERMINATE and outlives the call.
    if unsafe { TerminateProcess(process.as_raw_handle(), ENDED) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// The process `pid` opened with `access`; `None` when it may not be or has ended.
#[allow(unsafe_code, reason = "OpenProcess has no safe wrapper")]
fn open(pid: u32, access: u32) -> Option<OwnedHandle> {
    // SAFETY: no pointer arguments; a null handle is checked.
    let raw = unsafe { OpenProcess(access, 0, pid) };
    if raw.is_null() {
        return None;
    }
    // SAFETY: `raw` is the open handle just made, owned by nothing else, closed once.
    Some(unsafe { OwnedHandle::from_raw_handle(raw) })
}

/// The full path of the program `process` runs.
#[allow(unsafe_code, reason = "QueryFullProcessImageNameW has no safe wrapper")]
fn image_of(process: &OwnedHandle) -> Option<PathBuf> {
    let mut buffer = vec![0_u16; 32_768];
    let mut length = u32::try_from(buffer.len()).ok()?;
    // SAFETY: an open handle with PROCESS_QUERY_LIMITED_INFORMATION; `buffer` is writable for
    // `length` characters and `length` is a live `u32`, both outliving the call.
    let ok = unsafe {
        QueryFullProcessImageNameW(
            process.as_raw_handle(),
            PROCESS_NAME_WIN32,
            buffer.as_mut_ptr(),
            &mut length,
        )
    } != 0;
    let length = usize::try_from(length).ok()?;
    (ok && length <= buffer.len()).then(|| PathBuf::from(OsString::from_wide(&buffer[..length])))
}

/// The command line of `process`; `None` when it cannot be read.
#[allow(unsafe_code, reason = "NtQueryInformationProcess has no safe wrapper")]
fn command_line_of(process: &OwnedHandle) -> Option<String> {
    let mut needed = 0_u32;
    // SAFETY: an open handle; a null buffer of length 0 asks only for the size, written to the
    // live `needed`.
    let status = unsafe {
        NtQueryInformationProcess(
            process.as_raw_handle(),
            ProcessCommandLineInformation,
            null_mut(),
            0,
            &mut needed,
        )
    };
    if status != STATUS_INFO_LENGTH_MISMATCH || needed == 0 || needed > MAX_COMMAND_LINE_BYTES {
        return None;
    }
    let header = size_of::<UNICODE_STRING>();
    let bytes = usize::try_from(needed).ok()?.max(header);
    // Words of 8 bytes: aligned for the UNICODE_STRING at the start of the buffer.
    let mut words = vec![0_u64; bytes.div_ceil(8)];
    let length = u32::try_from(words.len() * 8).ok()?;
    // SAFETY: an open handle; `words` is writable for `length` bytes, aligned for the
    // structure, and outlives the call.
    let status = unsafe {
        NtQueryInformationProcess(
            process.as_raw_handle(),
            ProcessCommandLineInformation,
            words.as_mut_ptr().cast(),
            length,
            &mut needed,
        )
    };
    if status < 0 {
        return None;
    }
    // SAFETY: the call succeeded: the buffer starts with a UNICODE_STRING, aligned and whole.
    let text = unsafe { words.as_ptr().cast::<UNICODE_STRING>().read() };
    let start = words.as_ptr().addr();
    let end = start + words.len() * 8;
    let first = text.Buffer.addr();
    let chars = usize::from(text.Length) / 2;
    // The characters lie inside the buffer, after the header; anything else is not read.
    if text.Buffer.is_null()
        || first < start + header
        || first + chars * 2 > end
        || !first.is_multiple_of(2)
    {
        return None;
    }
    // SAFETY: `first .. first + chars * 2` was checked to lie inside `words`, which lives on,
    // and is aligned for `u16`.
    let wide = unsafe { std::slice::from_raw_parts(text.Buffer.cast_const(), chars) };
    Some(String::from_utf16_lossy(wide))
}

#[cfg(test)]
#[path = "own_windows_tests.rs"]
mod tests;
