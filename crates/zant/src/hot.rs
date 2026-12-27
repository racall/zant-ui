//! Hot reload: the side of the replaceable UI library.
//!
//! `zant run` keeps a host process with the native window alive and loads the
//! app's UI as a dynamic library. This module is what that library exposes:
//! [`hot_entry!`] exports the one C function the host looks up, and
//! [`Instance`] is the app running on the host's window. When a source file
//! changes, the host saves the state of the running instance
//! ([`crate::ui::App::hot_save`]), loads the rebuilt library, starts a new
//! instance with that state and drops the old one. The window never closes.
//!
//! Release builds do not use any of this; they are one statically linked
//! executable.

use std::cell::RefCell;
use std::rc::Rc;

use zant_sys::hot::ZantHotConfig;
use zant_sys::platform as ffi;

use crate::platform::platform::Window;
use crate::runtime::Runtime;
use crate::ui::{App, RunOptions};

pub use zant_sys::hot::{ABI_VERSION, ZantHotApi};

mod release;
pub use release::release_app;

/// One app running on a window the host owns.
pub struct Instance {
    core: Rc<RefCell<Runtime>>,
    /// Kept alive for the callbacks the host forwards; dropping it leaves the
    /// native window open.
    _window: Rc<Window>,
}

impl Instance {
    /// Starts `app` on `window`, restoring `state` (a snapshot of the previous
    /// version) first. Returns the instance and the callbacks the host must
    /// forward the window's events to.
    pub fn start(
        mut app: impl App,
        options: RunOptions,
        window: *mut ffi::ZantWindow,
        state: Option<&str>,
    ) -> (Instance, ffi::ZantHost) {
        let envelope = state.and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok());
        if let Some(value) = envelope.as_ref().and_then(|v| v.get("app")) {
            app.hot_load(&value.to_string());
        } else if let Some(state) = state {
            app.hot_load(state);
        }
        crate::motion::motion::set_enabled(
            !(crate::ui::app::env_flag("ZANT_NO_MOTION")
                || std::env::var_os("ZANT_HOT_SNAPSHOT").is_some()
                || crate::platform::platform::reduce_motion()),
        );
        let core = Rc::new(RefCell::new(Runtime::init(app, options)));
        if let Some(local) = envelope.as_ref().and_then(|v| v.get("local").cloned()) {
            core.borrow()
                .local_states
                .borrow_mut()
                .set_pending_hot(local);
        }
        if let Some(view) = envelope.as_ref().and_then(|v| v.get("view").cloned()) {
            core.borrow_mut().restore_view_state(view);
        }
        let (window, host) = Window::adopt(
            window,
            crate::runtime::host::RuntimeHost::boxed(Rc::clone(&core)),
        );
        let window = Rc::new(window);
        crate::ui::app::start(&core, &window);
        window.request_redraw(0);
        (
            Instance {
                core,
                _window: window,
            },
            host,
        )
    }

    /// The state the next version restores.
    pub fn save(&self) -> Option<String> {
        let app = self.core.borrow().shared_app();
        let app = app
            .borrow()
            .hot_save()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
        let local = self.core.borrow().local_states.borrow().save_hot();
        let view = self.core.borrow().view_state();
        Some(serde_json::json!({"app": app, "local": local, "view": view}).to_string())
    }

    /// Shows `text` over the UI (a build error); `None` hides it.
    pub fn notice(&self, text: Option<String>) {
        let mut runtime = self.core.borrow_mut();
        runtime.hot_notice = text;
        runtime.invalidate();
    }

    /// Stops the app: timers and desktop registrations of this version end
    /// here; `exiting` also runs the app's exit hooks (the app ends, it is not
    /// being reloaded). The native window stays with the host.
    pub fn stop(self, exiting: bool) {
        self.core
            .borrow_mut()
            .cleanup_pointer(crate::runtime::pointer::Cleanup::Remount);
        if exiting {
            let app = self.core.borrow().shared_app();
            app.borrow_mut().on_exit();
        }
        crate::tsx::timers::set_running(false);
        crate::ui::app::stop(&self.core);
        // Drop instance-owned app values before clearing the registries: their
        // destructors / effect cleanups may enqueue more work.
        drop(self);
        release_app();
    }
}

/// Copies `title` into the fixed C buffer (truncated at a character boundary).
pub fn write_title(out: &mut ZantHotConfig, title: &str) {
    let mut end = title.len().min(out.title.len() - 1);
    while !title.is_char_boundary(end) {
        end -= 1;
    }
    out.title[..end].copy_from_slice(&title.as_bytes()[..end]);
    out.title[end] = 0;
}

/// The native window options of `options`.
pub fn native_options(options: &RunOptions) -> ffi::ZantWindowOptions {
    crate::platform::platform::native_window_options(options.window)
}

mod abi;
pub use abi::{api_destroy, api_notice, api_save, state_text};

/// The C types [`hot_entry!`] names.
pub mod sys {
    pub use zant_sys::hot::ZantHotConfig;
    pub use zant_sys::platform::{ZantHost, ZantWindow};
}
