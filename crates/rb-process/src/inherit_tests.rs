//! RB-099-32: the standard handles a process was given stay its own - a program it starts
//! (the autostarted window of `rbrowser mcp`, `rbrowser.exe` under the console twin) no longer
//! holds an MCP client's pipes, so the bridge and the twin end when the client goes.

use super::*;

#[test]
fn keeping_the_standard_handles_never_fails() {
    keep_std_handles_to_self();
    keep_std_handles_to_self();
}

/// On Windows the flag is read back: none of the three handles a child could inherit.
#[cfg(windows)]
#[test]
fn no_standard_handle_is_inheritable_afterwards() {
    keep_std_handles_to_self();
    for handle in platform::std_handles() {
        if let Some(flags) = platform::flags(handle) {
            assert_eq!(flags & platform::INHERIT, 0, "{handle:?}");
        }
    }
}
