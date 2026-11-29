//! Command-line support for apps with `cli.command` (see [`crate::cli`]):
//! the Windows console attach and putting the command on PATH.

use std::path::{Path, PathBuf};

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

// ------------------------------------------------------------------ macOS

#[cfg(target_os = "macos")]
const BIN: &str = "/usr/local/bin";

#[cfg(target_os = "macos")]
fn link(command: &str) -> PathBuf {
    Path::new(BIN).join(command)
}

#[cfg(target_os = "macos")]
pub fn tool_status(command: &str) -> ToolState {
    let Some(exe) = current_exe() else {
        return ToolState::Unavailable;
    };
    if exe.to_string_lossy().contains("/AppTranslocation/") {
        return ToolState::Unavailable;
    }
    let link = link(command);
    match std::fs::symlink_metadata(&link) {
        Err(_) => ToolState::Missing,
        Ok(meta) if !meta.file_type().is_symlink() => ToolState::Stale,
        Ok(_) => match link.canonicalize() {
            Ok(target) if target == exe => ToolState::Installed,
            _ => ToolState::Stale,
        },
    }
}

/// An AppleScript string literal.
#[cfg(target_os = "macos")]
fn apple_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// A single-quoted shell word.
#[cfg(target_os = "macos")]
fn shell_word(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Runs `script` with sh, as the user when that is enough, else as an
/// administrator (the system password dialog).
#[cfg(target_os = "macos")]
fn run_shell(script: &str, needs_admin: bool) -> Result<(), String> {
    use std::process::Command;
    let output = if needs_admin {
        Command::new("/usr/bin/osascript")
            .arg("-e")
            .arg(format!(
                "do shell script {} with administrator privileges",
                apple_string(script)
            ))
            .output()
    } else {
        Command::new("/bin/sh").arg("-c").arg(script).output()
    }
    .map_err(|error| error.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
    // -128: the user cancelled the password dialog
    if message.contains("-128") {
        return Err("cancelled".into());
    }
    Err(if message.is_empty() {
        "failed".into()
    } else {
        message
    })
}

#[cfg(target_os = "macos")]
fn writable(dir: &str) -> bool {
    let probe = Path::new(dir).join(format!(".zant-probe-{}", std::process::id()));
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

#[cfg(target_os = "macos")]
pub fn install_tool(command: &str) -> Result<(), String> {
    if tool_status(command) == ToolState::Unavailable {
        return Err("unavailable".into());
    }
    let exe = current_exe().ok_or("unavailable")?;
    let link = link(command);
    if let Ok(meta) = std::fs::symlink_metadata(&link)
        && !meta.file_type().is_symlink()
    {
        // never replace a real file someone put there
        return Err(format!("{} exists", link.display()));
    }
    let script = format!(
        "mkdir -p {bin} && ln -sfn {exe} {link}",
        bin = shell_word(BIN),
        exe = shell_word(&exe.to_string_lossy()),
        link = shell_word(&link.to_string_lossy()),
    );
    run_shell(&script, !writable(BIN))
}

#[cfg(target_os = "macos")]
pub fn uninstall_tool(command: &str) -> Result<(), String> {
    let link = link(command);
    match std::fs::symlink_metadata(&link) {
        Err(_) => return Ok(()),
        Ok(meta) if !meta.file_type().is_symlink() => {
            return Err(format!("{} is not a link", link.display()));
        }
        Ok(_) => {}
    }
    if std::fs::remove_file(&link).is_ok() {
        return Ok(());
    }
    run_shell(
        &format!("rm -f {}", shell_word(&link.to_string_lossy())),
        true,
    )
}

#[cfg(target_os = "macos")]
pub fn attach_console() -> bool {
    true
}

// ---------------------------------------------------------------- Windows

#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    pub type Handle = *mut c_void;
    pub const HKEY_CURRENT_USER: usize = 0x8000_0001;
    pub const KEY_QUERY_VALUE: u32 = 0x0001;
    pub const KEY_SET_VALUE: u32 = 0x0002;
    pub const REG_SZ: u32 = 1;
    pub const REG_EXPAND_SZ: u32 = 2;
    pub const ERROR_FILE_NOT_FOUND: i32 = 2;
    pub const ERROR_MORE_DATA: i32 = 234;
    pub const STD_INPUT_HANDLE: u32 = -10i32 as u32;
    pub const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    pub const STD_ERROR_HANDLE: u32 = -12i32 as u32;
    pub const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    pub const ERROR_ACCESS_DENIED: u32 = 5;
    pub const GENERIC_READ: u32 = 0x8000_0000;
    pub const GENERIC_WRITE: u32 = 0x4000_0000;
    pub const FILE_SHARE_READ: u32 = 1;
    pub const FILE_SHARE_WRITE: u32 = 2;
    pub const OPEN_EXISTING: u32 = 3;
    pub const INVALID_HANDLE_VALUE: isize = -1;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn AttachConsole(process: u32) -> i32;
        pub fn SetConsoleCtrlHandler(handler: *const c_void, add: i32) -> i32;
        pub fn GetLastError() -> u32;
        pub fn GetStdHandle(which: u32) -> Handle;
        pub fn SetStdHandle(which: u32, handle: Handle) -> i32;
        pub fn GetConsoleMode(handle: Handle, mode: *mut u32) -> i32;
        pub fn GetFileType(handle: Handle) -> u32;
        pub fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            security: *mut c_void,
            disposition: u32,
            flags: u32,
            template: Handle,
        ) -> Handle;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        pub fn RegOpenKeyExW(
            key: usize,
            sub_key: *const u16,
            options: u32,
            access: u32,
            result: *mut usize,
        ) -> i32;
        pub fn RegQueryValueExW(
            key: usize,
            name: *const u16,
            reserved: *mut u32,
            kind: *mut u32,
            data: *mut u8,
            size: *mut u32,
        ) -> i32;
        pub fn RegSetValueExW(
            key: usize,
            name: *const u16,
            reserved: u32,
            kind: u32,
            data: *const u8,
            size: u32,
        ) -> i32;
        pub fn RegCloseKey(key: usize) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn SendMessageTimeoutW(
            window: usize,
            message: u32,
            wparam: usize,
            lparam: isize,
            flags: u32,
            timeout: u32,
            result: *mut usize,
        ) -> isize;
    }

    pub fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

#[cfg(windows)]
pub fn attach_console() -> bool {
    use win::*;
    // SAFETY: plain Win32 calls; the names are NUL-terminated UTF-16.
    unsafe {
        // a console program (a debug build) already has one
        let attached =
            AttachConsole(ATTACH_PARENT_PROCESS) != 0 || GetLastError() == ERROR_ACCESS_DENIED;
        if !attached {
            return false;
        }
        // normal Ctrl+C for this process and the programs it starts, even
        // when a parent passed down "ignore Ctrl+C" (an older launcher)
        SetConsoleCtrlHandler(std::ptr::null(), 0);
        // keep handles the parent gave us (a console, a pipe or a file);
        // fill the missing ones from the console
        let usable = |handle: Handle| {
            !handle.is_null() && handle as isize != INVALID_HANDLE_VALUE && {
                let mut mode = 0;
                GetConsoleMode(handle, &mut mode) != 0 || GetFileType(handle) != 0
            }
        };
        for (which, name) in [
            (STD_INPUT_HANDLE, "CONIN$"),
            (STD_OUTPUT_HANDLE, "CONOUT$"),
            (STD_ERROR_HANDLE, "CONOUT$"),
        ] {
            if usable(GetStdHandle(which)) {
                continue;
            }
            let name = wide(name);
            let handle = CreateFileW(
                name.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null_mut(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            );
            if handle as isize != INVALID_HANDLE_VALUE {
                SetStdHandle(which, handle);
            }
        }
    }
    true
}

/// `<exe folder>\bin`, where `zant package` puts the console launcher.
#[cfg(windows)]
fn bin_dir() -> Option<PathBuf> {
    Some(current_exe()?.parent()?.join("bin"))
}

#[cfg(windows)]
fn same_dir(a: &str, b: &Path) -> bool {
    let norm = |s: &str| {
        s.trim()
            .trim_matches('"')
            .trim_end_matches(['\\', '/'])
            .replace('/', "\\")
            .to_lowercase()
    };
    let a = norm(a);
    // `%LOCALAPPDATA%\…` entries
    let expanded = expand(&a);
    let b = norm(&b.to_string_lossy());
    let b = b.strip_prefix(r"\\?\").unwrap_or(&b).to_string();
    a == b || expanded == b
}

#[cfg(windows)]
fn expand(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                let name = &after[..end];
                match std::env::var(name) {
                    Ok(value) => out.push_str(&value.to_lowercase()),
                    Err(_) => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// The user's `Path` (HKCU\Environment) and its registry type.
#[cfg(windows)]
fn read_user_path() -> Result<(String, u32), String> {
    use win::*;
    let (sub, name) = (wide("Environment"), wide("Path"));
    // SAFETY: the key is closed before returning; the buffer size is the
    // one the registry asked for.
    unsafe {
        let mut key = 0usize;
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut key,
        ) != 0
        {
            return Ok((String::new(), REG_EXPAND_SZ));
        }
        let mut kind = 0u32;
        let mut size = 0u32;
        let mut result = RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            std::ptr::null_mut(),
            &mut size,
        );
        let mut buffer: Vec<u16> = Vec::new();
        while result == 0 || result == ERROR_MORE_DATA {
            buffer.resize((size as usize).div_ceil(2) + 1, 0);
            size = (buffer.len() * 2) as u32;
            result = RegQueryValueExW(
                key,
                name.as_ptr(),
                std::ptr::null_mut(),
                &mut kind,
                buffer.as_mut_ptr().cast(),
                &mut size,
            );
            if result == 0 {
                break;
            }
        }
        RegCloseKey(key);
        if result == ERROR_FILE_NOT_FOUND {
            return Ok((String::new(), REG_EXPAND_SZ));
        }
        if result != 0 {
            return Err(format!("RegQueryValueExW {result}"));
        }
        buffer.truncate(size as usize / 2);
        while buffer.last() == Some(&0) {
            buffer.pop();
        }
        let kind = if kind == REG_SZ {
            REG_SZ
        } else {
            REG_EXPAND_SZ
        };
        Ok((String::from_utf16_lossy(&buffer), kind))
    }
}

#[cfg(windows)]
fn write_user_path(value: &str, kind: u32) -> Result<(), String> {
    use win::*;
    let (sub, name, data) = (wide("Environment"), wide("Path"), wide(value));
    let environment = wide("Environment");
    // SAFETY: as in `read_user_path`; `data` is NUL-terminated UTF-16 and
    // its byte length includes the terminator.
    unsafe {
        let mut key = 0usize;
        let opened = RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_SET_VALUE, &mut key);
        if opened != 0 {
            return Err(format!("RegOpenKeyExW {opened}"));
        }
        let result = RegSetValueExW(
            key,
            name.as_ptr(),
            0,
            kind,
            data.as_ptr().cast(),
            (data.len() * 2) as u32,
        );
        RegCloseKey(key);
        if result != 0 {
            return Err(format!("RegSetValueExW {result}"));
        }
        // new terminals (Explorer's children) pick up the change
        let mut ignored = 0usize;
        SendMessageTimeoutW(
            0xffff,
            0x001a,
            0,
            environment.as_ptr() as isize,
            0x0002,
            3000,
            &mut ignored,
        );
    }
    Ok(())
}

#[cfg(windows)]
pub fn tool_status(command: &str) -> ToolState {
    let Some(bin) = bin_dir() else {
        return ToolState::Unavailable;
    };
    if !bin.join(format!("{command}.exe")).is_file() {
        return ToolState::Unavailable;
    }
    let Ok((path, _)) = read_user_path() else {
        return ToolState::Missing;
    };
    if path.split(';').any(|entry| same_dir(entry, &bin)) {
        ToolState::Installed
    } else {
        ToolState::Missing
    }
}

#[cfg(windows)]
pub fn install_tool(command: &str) -> Result<(), String> {
    if tool_status(command) == ToolState::Unavailable {
        return Err("unavailable".into());
    }
    let bin = bin_dir().ok_or("unavailable")?;
    let (path, kind) = read_user_path()?;
    if path.split(';').any(|entry| same_dir(entry, &bin)) {
        return Ok(());
    }
    let bin = bin.to_string_lossy();
    let bin = bin.strip_prefix(r"\\?\").unwrap_or(&bin);
    let trimmed = path.trim_end_matches(';');
    let next = if trimmed.is_empty() {
        bin.to_string()
    } else {
        format!("{trimmed};{bin}")
    };
    write_user_path(&next, kind)
}

#[cfg(windows)]
pub fn uninstall_tool(_command: &str) -> Result<(), String> {
    let bin = bin_dir().ok_or("unavailable")?;
    let (path, kind) = read_user_path()?;
    let kept: Vec<&str> = path
        .split(';')
        .filter(|entry| !same_dir(entry, &bin))
        .collect();
    let next = kept.join(";");
    if next == path {
        return Ok(());
    }
    write_user_path(&next, kind)
}

// ------------------------------------------------------------------ other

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

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn path_entries_compare_case_and_slash_insensitively() {
        let dir = Path::new(r"C:\Users\me\AppData\Local\Programs\App\bin");
        assert!(same_dir(
            r"c:\users\me\appdata\local\programs\app\bin\",
            dir
        ));
        assert!(same_dir(
            r#""C:/Users/me/AppData/Local/Programs/App/bin""#,
            dir
        ));
        assert!(!same_dir(r"C:\Users\me\AppData\Local\Programs\App", dir));
    }
}

#[cfg(all(test, target_os = "macos"))]
mod mac_tests {
    use super::*;

    #[test]
    fn shell_and_applescript_quoting() {
        assert_eq!(
            shell_word("/Applications/My App.app"),
            "'/Applications/My App.app'"
        );
        assert_eq!(shell_word("it's"), "'it'\\''s'");
        assert_eq!(apple_string(r#"a "b" \c"#), r#""a \"b\" \\c""#);
        // a link that does not exist is missing, not stale
        assert_eq!(tool_status("zant-test-no-such-command"), ToolState::Missing);
    }
}
