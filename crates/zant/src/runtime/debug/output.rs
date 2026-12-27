//! Frame diagnostics must not block a draw callback. In particular a pipe
//! read by desktop automation can stop draining during a modal window move.
use crate::platform::diagnostics;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, Weak};
use std::thread::JoinHandle;

/// A lazy, bounded stderr writer for optional UI diagnostics. Clones of an
/// active writer share the queue. The last owner joins the worker on
/// shutdown, abandoning undeliverable lines if the reader has stalled.
#[derive(Clone, Debug, Default)]
pub struct DiagnosticOutput(Option<Arc<Output>>);

impl DiagnosticOutput {
    /// One writer per UI thread, kept alive only by its active users.
    pub(crate) fn active() -> Self {
        thread_local! {
            static SHARED: std::cell::RefCell<Weak<Output>> =
                const { std::cell::RefCell::new(Weak::new()) };
        }
        SHARED.with(|slot| {
            let mut weak = slot.borrow_mut();
            let output = weak.upgrade().unwrap_or_else(|| {
                let output = Arc::new(Output::new(diagnostics::Stderr));
                *weak = Arc::downgrade(&output);
                output
            });
            Self(Some(output))
        })
    }

    pub(crate) fn send(&self, line: String) {
        if let Some(writer) = &self.0 {
            writer.log(line);
        }
    }

    #[cfg(test)]
    pub(crate) fn with_sink(sink: impl Write + Send + 'static) -> Self {
        Self(Some(Arc::new(Output::new(sink))))
    }

    /// Queue a line without waiting for I/O. Drops new lines when 32 are
    /// pending or the output is unavailable. Never use for application data.
    pub fn log(&mut self, line: String) {
        if self.0.is_none() {
            *self = Self::active();
        }
        self.send(line);
    }
}

#[derive(Debug)]
struct Output {
    stopping: Arc<AtomicBool>,
    sender: Option<SyncSender<String>>,
    worker: Option<JoinHandle<()>>,
}

impl Output {
    fn new(mut sink: impl Write + Send + 'static) -> Self {
        let (sender, receiver) = sync_channel::<String>(32);
        let stopping = Arc::new(AtomicBool::new(false));
        let stop = stopping.clone();
        let worker = std::thread::Builder::new()
            .name("zant-diagnostics".into())
            .spawn(move || {
                for line in receiver {
                    let mut bytes = line.as_bytes();
                    while !bytes.is_empty() {
                        match sink.write(bytes) {
                            Ok(0) => return,
                            Ok(n) => bytes = &bytes[n..],
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                                if stop.load(Ordering::Acquire) {
                                    return;
                                }
                                std::thread::park_timeout(std::time::Duration::from_millis(10));
                            }
                            Err(_) => return,
                        }
                    }
                }
            })
            .ok();
        Self {
            stopping,
            sender: Some(sender),
            worker,
        }
    }

    fn log(&self, mut line: String) {
        // A stalled consumer can lose diagnostics, never stall the window
        // or grow an unbounded queue of slow-frame messages.
        line.push('\n');
        if let Some(tx) = &self.sender {
            let _ = tx.try_send(line);
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        // Finish before a hot-reloaded application library is unloaded.
        self.stopping.store(true, Ordering::Release);
        self.sender.take();
        if let Some(worker) = self.worker.take() {
            diagnostics::finish(worker);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, channel};

    struct Blocked(Receiver<()>, Vec<u8>);
    impl Write for Blocked {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if self.1.is_empty() {
                self.0.recv().unwrap();
            }
            self.1.extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    impl Drop for Blocked {
        fn drop(&mut self) {
            assert!(self.1.starts_with(b"0\n1\n"));
            assert!(self.1.len() < 128);
        }
    }

    #[test]
    fn frames_do_not_wait_for_a_blocked_consumer() {
        let (release, wait) = channel();
        let mut output = Output::new(Blocked(wait, Vec::new()));
        for n in 0..1000 {
            output.log(n.to_string());
        }
        release.send(()).unwrap();
        output.sender.take();
        output.worker.take().unwrap().join().unwrap();
    }
}
