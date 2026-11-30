//! The standard handles stay this process's own (RB-099-32). Windows hands a child every handle
//! its starter marked inheritable, and a handle a process was given as its stdin, stdout or
//! stderr arrives marked so: `rbrowser mcp` started the window with an MCP client's pipes in it,
//! and the console twin `rbrowser.com` gave them to `rbrowser.exe`. Then the client's pipe
//! stays open after the bridge ended, and the twin waits for a pipe that never closes. Rust's
//! `Stdio::inherit` duplicates a standard handle for the child it names, so clearing the flag
//! on the originals takes nothing from a spawn that asks for them. Elsewhere nothing changes:
//! Unix hands a child its standard streams only as `Stdio` says.

/// Clears the inherit flag of this process's stdin, stdout and stderr; one that cannot be
/// changed (none was given, a console handle of old) keeps its flag.
pub fn keep_std_handles_to_self() {
    #[cfg(windows)]
    {
        for handle in platform::std_handles() {
            platform::keep(handle);
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::os::windows::io::{AsRawHandle, RawHandle};

    use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};

    /// The flag a child inherits a handle by.
    #[cfg(test)]
    pub const INHERIT: u32 = HANDLE_FLAG_INHERIT;

    /// This process's stdin, stdout and stderr; null where none was given.
    pub fn std_handles() -> [RawHandle; 3] {
        [
            std::io::stdin().as_raw_handle(),
            std::io::stdout().as_raw_handle(),
            std::io::stderr().as_raw_handle(),
        ]
    }

    /// Clears the inherit flag of `handle`; a null handle is skipped, a failure ignored.
    #[allow(unsafe_code, reason = "SetHandleInformation has no safe wrapper")]
    pub fn keep(handle: RawHandle) {
        if handle.is_null() {
            return;
        }
        // SAFETY: `handle` is one of this process's standard handles, open for its life; the
        // call changes only its inherit flag.
        let _ = unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
    }

    /// The flags of `handle`; `None` for a null handle or one that cannot be read.
    #[allow(unsafe_code, reason = "GetHandleInformation has no safe wrapper")]
    #[cfg(test)]
    pub fn flags(handle: RawHandle) -> Option<u32> {
        if handle.is_null() {
            return None;
        }
        let mut flags = 0_u32;
        // SAFETY: an open handle of this process and a live `u32` to write to.
        let ok =
            unsafe { windows_sys::Win32::Foundation::GetHandleInformation(handle, &mut flags) }
                != 0;
        ok.then_some(flags)
    }
}

#[cfg(test)]
#[path = "inherit_tests.rs"]
mod tests;
