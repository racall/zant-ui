//! `zant-hot-host <ui library>`: the process `zant run` keeps alive.
//!
//! It owns the native window and the shared native layer. The app's UI (the
//! generated TSX code and its `native/` modules) is a dynamic library loaded
//! at start and replaced on every rebuild; the Rust framework is shared. The host
//! saves the state of the running version, stops it, loads the new library
//! and starts it on the same window with that state. The window never closes.
//!
//! Commands arrive on stdin, one per line:
//!
//! - `load <path>`: switch to the UI library at `path`;
//! - `notice <text>`: show a message over the UI (a build error; `\n` and
//!   `\\` escaped);
//! - `clear`: hide the message.

#![deny(
    unsafe_code,
    unsafe_op_in_unsafe_fn,
    clippy::undocumented_unsafe_blocks
)]

#[allow(unsafe_code)]
mod abi;
mod checkpoint;
mod control;
mod debug;
#[allow(unsafe_code)]
mod library;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use abi::{Current, save, start};
use library::Library;
use zant_sys::platform::ZantWindow;

/// Commands read from stdin, drained on the UI thread.
static COMMANDS: Mutex<VecDeque<Command>> = Mutex::new(VecDeque::new());
/// The window, for the stdin thread's wake-ups (thread-safe per platform.h).
static WINDOW: std::sync::atomic::AtomicPtr<ZantWindow> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

enum Command {
    Load(Result<Library, String>, std::time::Duration),
    Notice(String),
    Clear,
    Checkpoint(PathBuf),
    Quit,
    Control(control::Action),
}

thread_local! {
    static CURRENT: RefCell<Option<Current>> = const { RefCell::new(None) };
}

fn main() {
    let Some(path) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: zant-hot-host <ui library> [--deps <Rust dylib directory>]");
        std::process::exit(2);
    };
    let mut args = std::env::args_os().skip(2);
    while let Some(arg) = args.next() {
        if arg == "--deps" {
            let result = args
                .next()
                .ok_or_else(|| "missing --deps directory".to_string())
                .and_then(|path| library::dependencies(Path::new(&path)));
            if let Err(message) = result {
                eprintln!("[zant] {message}");
                std::process::exit(1);
            }
        }
    }
    let library = match Library::load(&path) {
        Ok(library) => library,
        Err(message) => {
            eprintln!("[zant] {message}");
            std::process::exit(1);
        }
    };
    zant_sys::init();

    let window = abi::create_window(&library);
    if window.is_null() {
        eprintln!("[zant] window creation failed");
        std::process::exit(1);
    }
    WINDOW.store(window, std::sync::atomic::Ordering::Release);

    let state = checkpoint::resume();
    match start(library, window, state.as_deref()) {
        Ok(current) => CURRENT.with(|slot| *slot.borrow_mut() = Some(current)),
        Err(message) => {
            eprintln!("[zant] {message}");
            std::process::exit(1);
        }
    }
    debug::loaded(window);
    std::thread::spawn(read_commands);
    control::start();

    abi::run(window);
    if let Some(current) = CURRENT.with(|slot| slot.borrow_mut().take()) {
        current.stop(true);
    }
    WINDOW.store(std::ptr::null_mut(), std::sync::atomic::Ordering::Release);
    abi::destroy_window(window);
}

/// Reads stdin commands and wakes the UI thread for each.
fn read_commands() {
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let command = if let Some(path) = line.strip_prefix("load ") {
            let started = Instant::now();
            let library = Library::load(Path::new(path));
            let elapsed = started.elapsed();
            #[cfg(target_os = "macos")]
            if elapsed > std::time::Duration::from_millis(250)
                && std::env::var_os("ZANT_HOT_QUIET").is_none_or(|value| value != "1")
            {
                static HINT: std::sync::Once = std::sync::Once::new();
                HINT.call_once(|| {
                    eprintln!(
                        "[zant] 提示：macOS 每次加载新编译的库要做一次安全扫描（本次 {} ms）。在「系统设置 › 隐私与安全性 › 开发者工具」中加入你的终端，可省去这段时间。",
                        elapsed.as_millis()
                    );
                });
            }
            Command::Load(library, elapsed)
        } else if let Some(text) = line.strip_prefix("notice ") {
            Command::Notice(unescape(text))
        } else if let Some(path) = line.strip_prefix("checkpoint ") {
            Command::Checkpoint(path.into())
        } else if line == "clear" {
            Command::Clear
        } else {
            continue;
        };
        enqueue(command);
    }
    enqueue(Command::Quit);
}

fn enqueue(command: Command) {
    COMMANDS.lock().expect("commands").push_back(command);
    let window = WINDOW.load(std::sync::atomic::Ordering::Acquire);
    if !window.is_null() {
        abi::wake(window);
    }
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// Runs the queued commands (UI thread, from the wake callback).
fn run_commands() {
    loop {
        let Some(command) = COMMANDS.lock().expect("commands").pop_front() else {
            return;
        };
        match command {
            Command::Load(library, elapsed) => reload(library, elapsed),
            Command::Control(action) => control::dispatch(action),
            Command::Notice(text) => notice(&text),
            Command::Clear => notice(""),
            Command::Checkpoint(path) => {
                let state = CURRENT.with(|slot| slot.borrow().as_ref().and_then(save));
                checkpoint::write(&path, state.as_deref());
            }
            Command::Quit => abi::quit(),
        }
    }
}

fn notice(text: &str) {
    CURRENT.with(|slot| {
        if let Some(current) = slot.borrow().as_ref() {
            current.notice(text);
        }
    });
}

/// Replaces the running UI with the library at `path`, carrying the state.
fn reload(loaded: Result<Library, String>, t_load: std::time::Duration) {
    let begin = Instant::now();
    let library = match loaded {
        Ok(library) => library,
        Err(message) => {
            eprintln!("[zant] {message}");
            notice(&message);
            return;
        }
    };
    let Some(old) = CURRENT.with(|slot| slot.borrow_mut().take()) else {
        return;
    };
    let window = WINDOW.load(std::sync::atomic::Ordering::Acquire);
    let state = save(&old);
    debug::state(state.as_deref());
    let t_save = begin.elapsed();
    // the old version goes first: both share the native app-event handler,
    // tray and hotkeys, which the new version installs again
    let stopped = old.stop(false);
    let t_destroy = begin.elapsed();
    let current = match start(library, window, state.as_deref()) {
        Ok(current) => {
            stopped.unload();
            eprintln!("[zant] reloaded in {} ms", begin.elapsed().as_millis());
            if std::env::var_os("ZANT_HOT_TRACE").is_some() {
                eprintln!(
                    "[zant-hot] load_ms={:.3} save_ms={:.3} destroy_ms={:.3} create_ms={:.3}",
                    t_load.as_secs_f64() * 1000.0,
                    t_save.as_secs_f64() * 1000.0,
                    (t_destroy - t_save).as_secs_f64() * 1000.0,
                    (begin.elapsed() - t_destroy).as_secs_f64() * 1000.0
                );
            }
            current
        }
        Err(message) => {
            eprintln!("[zant] {message}; keeping the previous version");
            stopped.library.trace("kept");
            match start(stopped.library, window, state.as_deref()) {
                Ok(current) => {
                    current.notice(&message);
                    current
                }
                Err(again) => {
                    eprintln!("[zant] {again}");
                    std::process::exit(1);
                }
            }
        }
    };
    CURRENT.with(|slot| *slot.borrow_mut() = Some(current));
    debug::loaded(window);
    abi::redraw(window);
}
