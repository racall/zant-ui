//! Command-line support for apps with `cli.command` (see [`crate::cli`]):
//! the Windows console attach and putting the command on PATH.

use std::path::PathBuf;

/// Whether the app's command is on PATH (see [`crate::cli::tool_status`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolState {
    /// The command runs this copy of the app.
    Installed,
    /// Not installed.
    Missing,
    /// Installed for another copy (the app moved, or another copy installed
    /// it); installing again repairs it.
    Stale,
    /// This copy cannot install it: macOS App Translocation (run from a
    /// download / disk image), or a Windows build without the
    /// `bin\<command>.exe` launcher (not packaged by `zant package`).
    Unavailable,
}

fn current_exe() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .map(|exe| exe.canonicalize().unwrap_or(exe))
}

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{attach_console, install_tool, tool_status, uninstall_tool};
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{attach_console, install_tool, tool_status, uninstall_tool};

#[cfg(not(any(target_os = "macos", windows)))]
pub fn tool_status(_command: &str) -> ToolState {
    ToolState::Unavailable
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn install_tool(_command: &str) -> Result<(), String> {
    Err("unavailable".into())
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn uninstall_tool(_command: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn attach_console() -> bool {
    true
}
