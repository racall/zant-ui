//! All input, frame and presentation records for one runtime share a queue.
use super::DiagnosticOutput;
use crate::platform::platform::{FrameCounters, monotonic_us};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone)]
pub(crate) struct InputTrace {
    id: u64,
    output: DiagnosticOutput,
}

impl InputTrace {
    pub(crate) fn from_env() -> Option<Self> {
        std::env::var_os("ZANT_INPUT_TRACE")
            .filter(|v| !v.is_empty())
            .map(|_| Self::new(DiagnosticOutput::active()))
    }

    pub(crate) fn new(output: DiagnosticOutput) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            output,
        }
    }

    pub(crate) fn log(&self, message: std::fmt::Arguments<'_>) {
        self.output.send(format!(
            "[trace] {:.1} {message} window={}",
            monotonic_us() as f64 / 1000.0,
            self.id
        ));
    }

    pub(crate) fn complete(&self, c: FrameCounters, latency: i64) {
        self.log(format_args!(
            "begin={} host_drew={} borrow_failed={} present={} redraw_scheduled={}",
            c.begin, c.host_drew, c.borrow_failed, c.present, c.redraw_scheduled
        ));
        if latency >= 0 {
            self.log(format_args!(
                "presented +{:.1} ms after submit",
                latency as f64 / 1000.0
            ));
        }
    }
}
