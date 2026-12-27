//! Worker-only diagnostic I/O. Avoid the process stderr mutex (another
//! thread may own it indefinitely while a pipe reader is stopped).
use std::io::{self, Write};
use std::thread::JoinHandle;

pub(crate) struct Stderr;

impl Write for Stderr {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        write_stderr(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(unix)]
fn write_stderr(bytes: &[u8]) -> io::Result<usize> {
    #[repr(C)]
    struct PollFd {
        fd: i32,
        events: i16,
        revents: i16,
    }
    unsafe extern "C" {
        fn poll(fds: *mut PollFd, count: u32, timeout: i32) -> i32;
        fn write(fd: i32, data: *const u8, size: usize) -> isize;
    }
    // poll checks for room for an atomic pipe write. Keep each chunk at
    // most Darwin PIPE_BUF. Do not change O_NONBLOCK on shared stderr.
    const POLLOUT: i16 = 4;
    let mut fd = PollFd {
        fd: 2,
        events: POLLOUT,
        revents: 0,
    };
    // SAFETY: one writable pollfd and an immediate timeout.
    match unsafe { poll(&mut fd, 1, 0) } {
        0 => return Err(io::ErrorKind::WouldBlock.into()),
        -1 => return Err(io::Error::last_os_error()),
        _ if fd.revents & POLLOUT == 0 => return Err(io::ErrorKind::BrokenPipe.into()),
        _ => {}
    }
    // SAFETY: the slice is readable for the full length of this write.
    let n = unsafe { write(2, bytes.as_ptr(), bytes.len().min(512)) };
    if n < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(n as usize)
    }
}

#[cfg(windows)]
fn write_stderr(bytes: &[u8]) -> io::Result<usize> {
    use std::os::windows::io::AsHandle;
    let handle = io::stderr().as_handle().try_clone_to_owned()?;
    std::fs::File::from(handle).write(bytes)
}

pub(crate) fn finish(worker: JoinHandle<()>) {
    worker.thread().unpark();
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn CancelSynchronousIo(thread: *mut std::ffi::c_void) -> i32;
        }
        // A redirected synchronous WriteFile can already be in progress.
        // Repeat to cover the interval between the stop check and WriteFile.
        while !worker.is_finished() {
            // SAFETY: the JoinHandle owns a live native thread handle.
            unsafe { CancelSynchronousIo(worker.as_raw_handle()) };
            std::thread::yield_now();
        }
    }
    let _ = worker.join();
}
