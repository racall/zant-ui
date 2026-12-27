//! Native window and live instance operations. Only the UI thread owns
//! Current. Consuming it invalidates its callbacks before library unload.
use super::{CURRENT, Library, debug, run_commands};
use std::ffi::{CStr, c_void};
use zant_sys::hot::ZantHotConfig;
use zant_sys::platform::{self as ffi, ZantBeginFrame, ZantEvent, ZantHost, ZantWindow};

/// The running version of the UI.
pub(super) struct Current {
    library: Library,
    instance: *mut c_void,
    /// The callbacks of the running instance; the host's own table forwards
    /// every native callback here.
    table: ZantHost,
}

pub(super) struct Stopped {
    pub(super) library: Library,
}

impl Current {
    pub(super) fn notice(&self, text: &str) {
        // SAFETY: live instance and synchronous borrow of the message.
        unsafe { (self.library.api().notice)(self.instance, text.as_ptr(), text.len()) };
    }

    pub(super) fn stop(self, exiting: bool) -> Stopped {
        // SAFETY: the instance is consumed once by its own loaded library.
        unsafe { (self.library.api().destroy)(self.instance, i32::from(exiting)) };
        Stopped {
            library: self.library,
        }
    }
}

impl Stopped {
    pub(super) fn unload(self) {
        // SAFETY: stop returned and consumed the old instance and callback table.
        unsafe { self.library.unload() };
    }
}

pub(super) fn create_window(library: &Library) -> *mut ZantWindow {
    // the window the app asks for
    let mut config = ZantHotConfig {
        title: [0; 256],
        // SAFETY: plain C struct; `config` overwrites every field.
        options: unsafe { std::mem::zeroed() },
    };
    // SAFETY: valid out pointer.
    unsafe { (library.api().config)(&mut config) };
    let table = host_table();
    // SAFETY: NUL-terminated title (the library writes one), valid options and
    // table; the native side copies the table.
    unsafe { ffi::zant_window_create(config.title.as_ptr().cast(), &config.options, &table) }
}

pub(super) fn run(window: *mut ZantWindow) {
    // SAFETY: main owns the live window until the loop returns.
    unsafe { ffi::zant_window_run(window) };
}

pub(super) fn destroy_window(window: *mut ZantWindow) {
    // SAFETY: main has stopped the instance and removed the wake target.
    unsafe { ffi::zant_window_destroy(window) };
}

pub(super) fn wake(window: *mut ZantWindow) {
    // SAFETY: platform.h permits posting a wake from another thread.
    unsafe { ffi::zant_window_post_wake(window) };
}

pub(super) fn quit() {
    // SAFETY: dispatched on the UI thread inside the window loop.
    unsafe { ffi::zant_app_quit() };
}

pub(super) fn close(window: *mut ZantWindow) {
    // SAFETY: live host window during command dispatch on its UI thread.
    unsafe { ffi::zant_window_close(window) };
}

pub(super) fn snapshot(window: *mut ZantWindow, path: &CStr) {
    // SAFETY: live host window and native API copies the NUL-terminated path.
    unsafe { ffi::zant_window_schedule_snapshot(window, path.as_ptr(), 0) };
}

pub(super) fn empty_event() -> ZantEvent {
    // SAFETY: C event has no invalid zero bit patterns.
    unsafe { std::mem::zeroed() }
}

pub(super) fn dispatch(event: &ZantEvent) {
    // SAFETY: control keeps event and borrowed text live until return.
    unsafe { on_event(std::ptr::null_mut(), event) };
}

/// Starts the library's app on `window`.
pub(super) fn start(
    library: Library,
    window: *mut ZantWindow,
    state: Option<&[u8]>,
) -> Result<Current, String> {
    // SAFETY: the zeroed table is filled in by `create`.
    let mut table: ZantHost = unsafe { std::mem::zeroed() };
    let (data, len) = state.map_or((std::ptr::null(), 0), |state| (state.as_ptr(), state.len()));
    // SAFETY: live window, valid state buffer and out pointer.
    let instance = unsafe { (library.api().create)(window, data, len, &mut table) };
    if instance.is_null() {
        return Err("the app failed to start (it panicked; see the output above)".into());
    }
    Ok(Current {
        library,
        instance,
        table,
    })
}

/// The state snapshot of `current`.
pub(super) fn save(current: &Current) -> Option<Vec<u8>> {
    unsafe extern "C" fn sink(ctx: *mut c_void, data: *const u8, len: usize) {
        // SAFETY: `ctx` is the `Vec` below; `data` holds `len` bytes.
        let out = unsafe { &mut *(ctx as *mut Vec<u8>) };
        // SAFETY: save lends exactly len readable bytes until the sink returns.
        out.extend_from_slice(unsafe { std::slice::from_raw_parts(data, len) });
    }
    let mut out: Vec<u8> = Vec::new();
    // SAFETY: live instance; `sink` copies during the call.
    unsafe {
        (current.library.api().save)(current.instance, sink, (&mut out as *mut Vec<u8>).cast())
    };
    (!out.is_empty()).then_some(out)
}

// ---- the host's callback table: forwards to the running instance ---------

fn host_table() -> ZantHost {
    ZantHost {
        userdata: std::ptr::null_mut(),
        draw: Some(on_draw),
        frame_done: Some(on_frame_done),
        event: Some(on_event),
        ime_rect: Some(on_ime_rect),
        next_frame_delay: Some(on_next_frame_delay),
        titlebar_hit: Some(on_titlebar_hit),
        wake: Some(on_wake),
    }
}

/// The running instance's table (copied out, so no borrow is held while the
/// instance runs; it may reenter the host through a nested native loop).
fn table() -> Option<ZantHost> {
    CURRENT.with(|slot| {
        slot.borrow().as_ref().map(|current| ZantHost {
            userdata: current.table.userdata,
            draw: current.table.draw,
            frame_done: current.table.frame_done,
            event: current.table.event,
            ime_rect: current.table.ime_rect,
            next_frame_delay: current.table.next_frame_delay,
            titlebar_hit: current.table.titlebar_hit,
            wake: current.table.wake,
        })
    })
}

unsafe extern "C" fn on_draw(
    _userdata: *mut c_void,
    begin: ZantBeginFrame,
    context: *mut c_void,
    width: f32,
    height: f32,
    dpr: f32,
) -> i32 {
    if let Some(table) = table()
        && let Some(draw) = table.draw
    {
        // SAFETY: forwarding the native call to the instance's own callback.
        let result = unsafe { draw(table.userdata, begin, context, width, height, dpr) };
        if result > 0 {
            debug::frame();
        }
        return result;
    }
    0
}

unsafe extern "C" fn on_frame_done(_: *mut c_void, present: i32, redraw: i32, latency: i64) {
    if let Some(table) = table()
        && let Some(done) = table.frame_done
    {
        // SAFETY: the active instance owns this table for the call.
        unsafe { done(table.userdata, present, redraw, latency) };
    }
}

unsafe extern "C" fn on_event(_userdata: *mut c_void, event: *const ZantEvent) -> i32 {
    match table() {
        Some(ZantHost {
            userdata,
            event: Some(callback),
            ..
        }) => {
            // SAFETY: the active table owns userdata and borrows native arguments until return.
            unsafe { callback(userdata, event) }
        }
        _ => 0,
    }
}

unsafe extern "C" fn on_ime_rect(
    _userdata: *mut c_void,
    x: *mut f32,
    y: *mut f32,
    width: *mut f32,
    height: *mut f32,
) -> i32 {
    match table() {
        Some(ZantHost {
            userdata,
            ime_rect: Some(callback),
            ..
        }) => {
            // SAFETY: the active table owns userdata and borrows native arguments until return.
            unsafe { callback(userdata, x, y, width, height) }
        }
        _ => 0,
    }
}

unsafe extern "C" fn on_next_frame_delay(_userdata: *mut c_void) -> i32 {
    match table() {
        Some(ZantHost {
            userdata,
            next_frame_delay: Some(callback),
            ..
        }) => {
            // SAFETY: the active table owns userdata and borrows native arguments until return.
            unsafe { callback(userdata) }
        }
        _ => -1,
    }
}

unsafe extern "C" fn on_titlebar_hit(_userdata: *mut c_void, x: f32, y: f32) -> i32 {
    match table() {
        Some(ZantHost {
            userdata,
            titlebar_hit: Some(callback),
            ..
        }) => {
            // SAFETY: the active table owns userdata and borrows native arguments until return.
            unsafe { callback(userdata, x, y) }
        }
        _ => ffi::ZANT_HIT_CAPTION as i32,
    }
}

unsafe extern "C" fn on_wake(_userdata: *mut c_void) {
    run_commands();
    if let Some(table) = table()
        && let Some(wake) = table.wake
    {
        // SAFETY: the active instance owns userdata and the callback during dispatch.
        unsafe { wake(table.userdata) };
    }
}

pub(super) fn redraw(window: *mut ZantWindow) {
    // SAFETY: the host owns the window throughout reload.
    unsafe { ffi::zant_window_request_redraw(window, 0) };
}
