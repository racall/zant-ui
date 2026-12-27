//! Raw host pointers are borrowed only for the duration of each callback.
#![deny(unsafe_op_in_unsafe_fn, clippy::undocumented_unsafe_blocks)]
use super::Instance;
use std::ffi::c_void;
use zant_sys::hot::ZantHotSink;

/// # Safety
/// `state` must be null or point at `len` immutable bytes valid for `'a`.
#[allow(unsafe_code)]
pub unsafe fn state_text<'a>(state: *const u8, len: usize) -> Option<&'a str> {
    if state.is_null() || len == 0 {
        return None;
    }
    // SAFETY: the caller passes a valid buffer.
    std::str::from_utf8(unsafe { std::slice::from_raw_parts(state, len) }).ok()
}

/// # Safety
/// `instance` must come from `Box::into_raw(Box<Instance>)` and still be live.
/// The sink must accept the context and copy the bytes synchronously.
#[allow(unsafe_code)]
pub unsafe extern "C" fn api_save(instance: *mut c_void, sink: ZantHotSink, ctx: *mut c_void) {
    if instance.is_null() {
        return;
    }
    // SAFETY: the host retains the live boxed instance throughout this call.
    let instance = unsafe { &*(instance as *const Instance) };
    if let Some(state) = instance.save() {
        // SAFETY: the host's sink copies the bytes during the call.
        unsafe { sink(ctx, state.as_ptr(), state.len()) };
    }
}

/// # Safety
/// As [`api_save`]; `text` must be null or point at `len` bytes.
#[allow(unsafe_code)]
pub unsafe extern "C" fn api_notice(instance: *mut c_void, text: *const u8, len: usize) {
    if instance.is_null() {
        return;
    }
    // SAFETY: the host retains the live boxed instance throughout this call.
    let instance = unsafe { &*(instance as *const Instance) };
    // SAFETY: the host passes a valid buffer.
    let text = unsafe { state_text(text, len) };
    instance.notice(text.map(str::to_owned));
}

/// # Safety
/// As [`api_save`]; the instance must not be used afterwards.
#[allow(unsafe_code)]
pub unsafe extern "C" fn api_destroy(instance: *mut c_void, exiting: i32) {
    if instance.is_null() {
        return;
    }
    // SAFETY: destroy consumes the unique box returned by create exactly once.
    let instance = unsafe { Box::from_raw(instance as *mut Instance) };
    instance.stop(exiting != 0);
}

/// Exports the hot-reload entry of a UI library.
///
/// `$prepare` is an expression of type `(impl App, RunOptions)`: the app and
/// its window options. It is evaluated once for the window configuration and
/// once per instance.
///
/// ```ignore
/// zant::hot_entry!(zant::tsx::app::prepare::<crate::app::App>(config()));
/// ```
#[macro_export]
macro_rules! hot_entry {
    ($prepare:expr) => {
        unsafe extern "C" fn __zant_hot_config(out: *mut $crate::hot::sys::ZantHotConfig) {
            let (_, options) = $prepare;
            // SAFETY: the host passes a valid out pointer.
            let out = unsafe { &mut *out };
            $crate::hot::write_title(out, &options.title);
            out.options = $crate::hot::native_options(&options);
        }

        unsafe extern "C" fn __zant_hot_create(
            window: *mut $crate::hot::sys::ZantWindow,
            state: *const u8,
            state_len: usize,
            host: *mut $crate::hot::sys::ZantHost,
        ) -> *mut ::std::ffi::c_void {
            // SAFETY: the host passes a valid buffer (or null).
            let state = unsafe { $crate::hot::state_text(state, state_len) };
            // A panic must not unwind into the host: report it as a failed
            // start (null) so the host can keep the previous version.
            let started = ::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(|| {
                let (app, options) = $prepare;
                $crate::hot::Instance::start(app, options, window, state)
            }));
            match started {
                Ok((instance, table)) => {
                    // SAFETY: the host passes a valid out pointer.
                    unsafe { *host = table };
                    ::std::boxed::Box::into_raw(::std::boxed::Box::new(instance)).cast()
                }
                Err(_) => ::std::ptr::null_mut(),
            }
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn zant_hot_api() -> *const $crate::hot::ZantHotApi {
            static API: $crate::hot::ZantHotApi = $crate::hot::ZantHotApi {
                abi: $crate::hot::ABI_VERSION,
                config: __zant_hot_config,
                create: __zant_hot_create,
                save: $crate::hot::api_save,
                notice: $crate::hot::api_notice,
                destroy: $crate::hot::api_destroy,
            };
            &API
        }
    };
}
