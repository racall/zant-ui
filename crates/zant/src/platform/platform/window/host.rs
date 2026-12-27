//! Per-window FFI callbacks. A modal loop can enter a callback while another
//! is live, so only borrow the handler through RefCell, never &mut HostBox.
use super::*;
use std::cell::{Cell, RefCell};
use std::ffi::c_void;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameCounters {
    /// Native draw attempts, including those deferred before canvas acquisition.
    pub begin: u64,
    pub host_drew: u64,
    pub borrow_failed: u64,
    /// Submitted GPU frames or raster blits.
    pub present: u64,
    pub redraw_scheduled: u64,
}

pub(super) struct HostBox {
    handler: RefCell<Box<dyn HostHandler>>,
    pub(super) counters: Cell<FrameCounters>,
    retry: Cell<bool>,
    observer: Option<Box<dyn Fn(FrameCounters, i64)>>,
}

impl HostBox {
    pub(super) fn new(handler: Box<dyn HostHandler>) -> (Box<Self>, ffi::ZantHost) {
        let observer = handler.frame_observer();
        let mut host = Box::new(Self {
            handler: RefCell::new(handler),
            counters: Cell::default(),
            retry: Cell::default(),
            observer,
        });
        let table = ffi::ZantHost {
            userdata: std::ptr::from_mut(&mut *host).cast(),
            draw: Some(trampoline_draw),
            frame_done: Some(trampoline_frame_done),
            event: Some(trampoline_event),
            ime_rect: Some(trampoline_ime_rect),
            next_frame_delay: Some(trampoline_next_frame_delay),
            titlebar_hit: Some(trampoline_titlebar_hit),
            wake: Some(trampoline_wake),
        };
        (host, table)
    }
}

unsafe extern "C" fn trampoline_draw(
    userdata: *mut c_void,
    begin: ffi::ZantBeginFrame,
    context: *mut c_void,
    width: f32,
    height: f32,
    dpr: f32,
) -> i32 {
    // SAFETY: the window keeps its HostBox alive throughout the callback.
    let Some(host) = (unsafe { userdata.cast::<HostBox>().as_ref() }) else {
        return 0;
    };
    let mut acquire = begin;
    let drew = host.handler.try_borrow_mut().is_ok_and(|mut h| {
        h.try_draw(
            &mut || {
                // SAFETY: the native context lasts for this draw, and take
                // permits only one acquisition. Native code ends the frame.
                let canvas = unsafe { acquire.take()?(context) };
                (!canvas.is_null()).then(|| Canvas::from_opaque(canvas.cast()))
            },
            width,
            height,
            dpr,
        )
    });
    let busy = !drew && acquire.is_some();
    host.retry.set(busy);
    let mut counters = host.counters.get();
    counters.begin += 1;
    counters.host_drew += u64::from(drew);
    counters.borrow_failed += u64::from(busy);
    host.counters.set(counters);
    i32::from(drew) - i32::from(busy)
}

unsafe extern "C" fn trampoline_frame_done(
    userdata: *mut c_void,
    present: i32,
    redraw: i32,
    latency: i64,
) {
    // SAFETY: same window and lifetime as trampoline_draw.
    let Some(host) = (unsafe { userdata.cast::<HostBox>().as_ref() }) else {
        return;
    };
    let mut counters = host.counters.get();
    counters.present += u64::from(present != 0);
    counters.redraw_scheduled += u64::from(redraw != 0);
    host.counters.set(counters);
    if let Some(observe) = &host.observer {
        observe(counters, latency);
    }
}

unsafe extern "C" fn trampoline_event(
    userdata: *mut std::ffi::c_void,
    event: *const Event,
) -> std::os::raw::c_int {
    if userdata.is_null() || event.is_null() {
        return 0;
    }
    // SAFETY: `userdata` is our `HostBox`; the native side owns `event` for the
    // duration of the call.
    let (host, event) = unsafe { (&*(userdata as *const HostBox), &*event) };
    i32::from(
        host.handler
            .try_borrow_mut()
            .is_ok_and(|mut h| h.event(event)),
    )
}

unsafe extern "C" fn trampoline_ime_rect(
    userdata: *mut std::ffi::c_void,
    x: *mut f32,
    y: *mut f32,
    width: *mut f32,
    height: *mut f32,
) -> std::os::raw::c_int {
    if userdata.is_null() {
        return 0;
    }
    // SAFETY: `userdata` is our `HostBox`; the out pointers are valid per the header.
    let host = unsafe { &*(userdata as *const HostBox) };
    match host
        .handler
        .try_borrow_mut()
        .ok()
        .and_then(|mut h| h.ime_rect())
    {
        Some((rect_x, rect_y, rect_width, rect_height)) => {
            // SAFETY: the native caller passes four valid out pointers.
            unsafe {
                *x = rect_x;
                *y = rect_y;
                *width = rect_width;
                *height = rect_height;
            }
            1
        }
        None => 0,
    }
}

unsafe extern "C" fn trampoline_next_frame_delay(
    userdata: *mut std::ffi::c_void,
) -> std::os::raw::c_int {
    if userdata.is_null() {
        return -1;
    }
    // SAFETY: `userdata` is our `HostBox`.
    let host = unsafe { &*(userdata as *const HostBox) };
    // A one-shot timer (outside the 1..=16 animation range) avoids a
    // tight redraw loop if a modal callback keeps the borrow for a while.
    if host.retry.get() {
        return 17;
    }
    host.handler
        .try_borrow_mut()
        .map_or(-1, |mut h| h.next_frame_delay())
}

unsafe extern "C" fn trampoline_titlebar_hit(
    userdata: *mut std::ffi::c_void,
    x: f32,
    y: f32,
) -> std::os::raw::c_int {
    if userdata.is_null() {
        return hit::CLIENT;
    }
    // SAFETY: `userdata` is our `HostBox`.
    let host = unsafe { &*(userdata as *const HostBox) };
    host.handler
        .try_borrow_mut()
        .map_or(hit::CLIENT, |mut h| h.titlebar_hit(x, y))
}

unsafe extern "C" fn trampoline_wake(userdata: *mut std::ffi::c_void) {
    if userdata.is_null() {
        return;
    }
    // SAFETY: `userdata` is our `HostBox`.
    let host = unsafe { &*(userdata as *const HostBox) };
    if let Ok(mut h) = host.handler.try_borrow_mut() {
        h.wake();
    }
}
