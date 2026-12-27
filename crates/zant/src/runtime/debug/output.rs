//! Frame diagnostics must not block a draw callback. In particular a pipe
//! read by desktop automation can stop draining during a modal window move.
use std::io::Write;
use std::sync::Arc;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread::JoinHandle;

/// A lazy, bounded stderr writer for optional UI diagnostics. Clones of an
/// active writer share the queue. The final owner drains it on shutdown.
#[derive(Clone, Debug, Default)]
pub struct DiagnosticOutput(Option<Arc<Output>>);

impl DiagnosticOutput {
    /// Queue a line without waiting for I/O. Drops new lines when 32 are
    /// pending or the output is unavailable. Never use for application data.
    pub fn log(&mut self, line: String) {
        self.0
            .get_or_insert_with(|| Arc::new(Output::new(std::io::stderr())))
            .log(line);
    }
}

#[derive(Debug)]
struct Output {
    sender: Option<SyncSender<String>>,
    worker: Option<JoinHandle<()>>,
}

impl Output {
    fn new(mut sink: impl Write + Send + 'static) -> Self {
        let (sender, receiver) = sync_channel::<String>(32);
        let worker = std::thread::Builder::new()
            .name("zant-diagnostics".into())
            .spawn(move || {
                for line in receiver {
                    if sink.write_all(line.as_bytes()).is_err() {
                        break;
                    }
                }
            })
            .ok();
        Self {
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
        self.sender.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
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
