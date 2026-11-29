//! `bin\<command>.exe` of a packaged Windows app with `cli.command`.
//!
//! Release apps are GUI programs: a terminal neither waits for them nor gives
//! them its input and output. This console program does both: it starts
//! `..\<app>.exe` (`ZANT_LAUNCHER_TARGET`, set when `zant package` builds it)
//! with the same arguments and standard handles, waits, and exits with its
//! code. The app attaches to this console (`zant::cli::attach_console`).

use std::process::{Command, ExitCode};

/// The app's file name next to the `bin` folder, e.g. `Vbox.exe`.
const TARGET: &str = match option_env!("ZANT_LAUNCHER_TARGET") {
    Some(name) => name,
    None => "app.exe",
};

#[cfg(windows)]
fn ignore_ctrl_c() {
    type Handler = unsafe extern "system" fn(u32) -> i32;
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<Handler>, add: i32) -> i32;
    }
    /// Handled: this process stays and waits for the app, which gets the
    /// same event and decides.
    unsafe extern "system" fn handled(_event: u32) -> i32 {
        1
    }
    // SAFETY: registers a handler that lives as long as the process. Not
    // `SetConsoleCtrlHandler(NULL, TRUE)`: that "ignore Ctrl+C" flag is
    // inherited, and the app and every program it starts (a shell, ping)
    // would ignore Ctrl+C too.
    unsafe {
        SetConsoleCtrlHandler(Some(handled), 1);
    }
}

#[cfg(not(windows))]
fn ignore_ctrl_c() {}

fn main() -> ExitCode {
    let Some(app) = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.parent()?.join(TARGET)))
    else {
        eprintln!("cannot find {TARGET}");
        return ExitCode::from(127);
    };
    ignore_ctrl_c();
    match Command::new(&app)
        .args(std::env::args_os().skip(1))
        .env("ZANT_CLI_LAUNCHER", "1")
        .status()
    {
        // an exit code beyond a byte (a crash: 0xC0000005) maps to 1
        Ok(status) => match status.code() {
            Some(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
            None => ExitCode::FAILURE,
        },
        Err(error) => {
            eprintln!("{}: {error}", app.display());
            ExitCode::from(127)
        }
    }
}
