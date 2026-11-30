//! macOS: the command as a symbolic link in `/usr/local/bin`.

use std::path::{Path, PathBuf};

use super::{ToolState, current_exe};

const BIN: &str = "/usr/local/bin";

fn link(command: &str) -> PathBuf {
    Path::new(BIN).join(command)
}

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
fn apple_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// A single-quoted shell word.
fn shell_word(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Runs `script` with sh, as the user when that is enough, else as an
/// administrator (the system password dialog).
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

fn writable(dir: &str) -> bool {
    let probe = Path::new(dir).join(format!(".zant-probe-{}", std::process::id()));
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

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

pub fn attach_console() -> bool {
    true
}

// ---------------------------------------------------------------- Windows

#[cfg(test)]
mod tests {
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
