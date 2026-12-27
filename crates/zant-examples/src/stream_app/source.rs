//! Stream producers and the buffer shared with the view.
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use zant::ui;

/// Worker-shared buffer: appended under the mutex, read by the UI thread.
#[derive(Default)]
pub struct SharedInner {
    pub text: Vec<u8>,
    pub done: bool,
    pub deltas: usize,
}

/// The mutex-guarded shared buffer.
pub type Shared = Arc<Mutex<SharedInner>>;

pub(super) fn lock(shared: &Shared) -> MutexGuard<'_, SharedInner> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The stream source.
pub(super) enum Source {
    /// Simulated deltas from a document.
    Text(Vec<u8>),
    /// Server-sent events on stdin: `data: {"type":"text_delta","content":"…"}`.
    Sse,
    /// A recorded SSE stream, replayed one event per interval.
    SseReplay(Vec<u8>),
}

pub(super) fn read_file(path: &str) -> zant::Result<Vec<u8>> {
    Ok(std::fs::read(path)?)
}

/// Appends one delta to the shared buffer and wakes the UI.
pub fn append_delta(shared: &Shared, bytes: &[u8]) {
    {
        let mut inner = lock(shared);
        inner.text.extend_from_slice(bytes);
        inner.deltas += 1;
    }
    ui::post_wake();
}

/// Marks the stream as finished and wakes the UI.
pub fn finish(shared: &Shared) {
    {
        let mut inner = lock(shared);
        inner.done = true;
    }
    ui::post_wake();
}

fn sleep_ms(ms: u32) {
    std::thread::sleep(Duration::from_millis(u64::from(ms)));
}

/// Waits for the window, then appends `chars` bytes at a time.
pub(super) fn simulate(shared: Shared, text: Vec<u8>, chars: usize, ms: u32) {
    sleep_ms(400);
    let mut i: usize = 0;
    while i < text.len() {
        let mut end = text.len().min(i + chars);
        // never split a UTF-8 sequence (deltas are whole characters)
        while end < text.len() && (text[end] & 0xC0) == 0x80 {
            end += 1;
        }
        append_delta(&shared, &text[i..end]);
        i = end;
        sleep_ms(ms);
    }
    finish(&shared);
}

/// Reads SSE from stdin and appends the `content` of `text_delta` events.
pub(super) fn read_sse(shared: Shared) {
    let mut line: Vec<u8> = Vec::new();
    let mut buf = [0u8; 4096];
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    loop {
        let n = match std::io::Read::read(&mut input, &mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => break,
        };
        for &byte in &buf[..n] {
            if byte != b'\n' {
                line.push(byte);
                continue;
            }
            let text = String::from_utf8_lossy(&line);
            handle_sse_line(&shared, text.trim_matches(|c| c == ' ' || c == '\r'));
            line.clear();
        }
    }
    finish(&shared);
}

/// Replays recorded SSE lines, one event per `ms`.
pub(super) fn replay_sse(shared: Shared, recorded: Vec<u8>, ms: u32) {
    sleep_ms(400);
    for raw in recorded.split(|&byte| byte == b'\n') {
        let text = String::from_utf8_lossy(raw);
        let line = text.trim_matches(|c| c == ' ' || c == '\r');
        if !line.starts_with("data:") {
            continue;
        }
        handle_sse_line(&shared, line);
        sleep_ms(ms);
    }
    finish(&shared);
}

/// Handles one SSE line: a `data:` line with a `text_delta` appends its content.
pub fn handle_sse_line(shared: &Shared, line: &str) {
    let Some(rest) = line.strip_prefix("data:") else {
        return;
    };
    let json = rest.trim_matches(' ');
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
        return;
    };
    let Some(object) = value.as_object() else {
        return;
    };
    let Some(kind) = object.get("type").and_then(|value| value.as_str()) else {
        return;
    };
    if kind == "text_delta" {
        if let Some(content) = object.get("content").and_then(|value| value.as_str()) {
            append_delta(shared, content.as_bytes());
        }
    } else if kind == "turn_reset" {
        {
            let mut inner = lock(shared);
            inner.text.clear();
        }
        ui::post_wake();
    }
}
