//! Apps that also work as a command-line tool (`"cli": { "command": "…" }`
//! in app.config.json).
//!
//! With `cli.command` set, the generated `main` first calls the app's
//! `native/cli.rs`:
//!
//! ```ignore
//! /// `Some(exit code)`: handled on the command line; `None`: start the app.
//! pub fn main() -> Option<i32> {
//!     let args: Vec<String> = std::env::args().skip(1).collect();
//!     if args.first().map(String::as_str) != Some("--hello") {
//!         return None; // unknown arguments (e.g. `--zant-login`) start the GUI
//!     }
//!     zant::cli::attach_console();
//!     println!("hello");
//!     Some(0)
//! }
//! ```
//!
//! It runs before the single-instance check, the GUI and `native::register()`,
//! so it works while the app is open; it must not touch UI state. Hot reload
//! (`zant run`) does not call it: run `target/debug/<bin> …` instead.
//!
//! Windows release builds are GUI programs: `zant package` adds
//! `bin\<command>.exe`, a console launcher that starts the app with the
//! terminal's handles and waits for it, and [`attach_console`] connects the
//! app to that terminal. [`install_tool`] puts the command on PATH.

pub use crate::platform::cli::ToolState;

/// Connects a CLI run to the terminal it was started from: on Windows
/// attaches to the parent console (the launcher's), opens any standard
/// handle the parent did not pass and restores normal Ctrl+C handling (also
/// for the programs it starts). Call it only once the arguments are known
/// to be a CLI run: a GUI start attached to a console closes with it. False
/// when there is no console (started from Explorer). Elsewhere a no-op.
pub fn attach_console() -> bool {
    crate::platform::cli::attach_console()
}

/// Whether `command` on PATH runs this copy of the app.
///
/// macOS: a link `/usr/local/bin/<command>` to the running executable.
/// Windows: `<app folder>\bin` (the launcher) in the user's `Path`.
pub fn tool_status(command: &str) -> ToolState {
    crate::platform::cli::tool_status(command)
}

/// Puts `command` on PATH for this copy of the app (see [`tool_status`]).
///
/// macOS asks for an administrator password when `/usr/local/bin` is not
/// writable, and blocks until the dialog closes: call it off the UI thread.
/// `Err("cancelled")` when the user cancels the dialog. Windows updates the
/// user's `Path` (no elevation) and tells new terminals about it; terminals
/// that are already open keep their old PATH.
pub fn install_tool(command: &str) -> Result<(), String> {
    crate::platform::cli::install_tool(command)
}

/// Removes what [`install_tool`] added (macOS: only a link, never a file).
pub fn uninstall_tool(command: &str) -> Result<(), String> {
    crate::platform::cli::uninstall_tool(command)
}
