//! The paths on the command line: told apart from URLs, made absolute, and - when rBrowser is
//! started from WSL through interop - a Linux path translated to the Windows side
//! (`/home/u/app` -> `\\wsl.localhost\<distro>\home\u\app`, `/mnt/c/x` -> `C:\x`). The full
//! translation (network mode, other mounts) is `rb-wsl`'s (RB-030-04); this is the simple one
//! the CLI needs.

pub use rb_mcp_bridge::paths::{PathError, absolute, distro_from_cwd, translate, valid_distro};

/// Whether a positional argument names a folder rather than a URL: it starts with `.`, `/` or
/// `\`, or with a drive (`C:`, `C:\`, `C:/`).
pub fn looks_like_path(text: &str) -> bool {
    if text.starts_with(['.', '/', '\\']) {
        return true;
    }
    let mut chars = text.chars();
    let drive = chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.next() == Some(':');
    drive && matches!(chars.next(), None | Some('\\' | '/'))
}

#[cfg(test)]
#[path = "paths_tests.rs"]
mod tests;
