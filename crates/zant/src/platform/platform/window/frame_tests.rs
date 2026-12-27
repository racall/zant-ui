//! Exercise the actual callback table with a deterministic raster event loop.
use super::*;
use crate::platform::platform::{event_type, pointer_button};
use crate::renderer::renderer::Renderer;
use crate::runtime::debug::{DiagnosticOutput, InputTrace};
use crate::runtime::host::RuntimeHost;
use crate::runtime::{Runtime, window};
use crate::ui;
use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

#[derive(Default)]
struct App {
    clicks: usize,
    closes: usize,
}
impl ui::App for App {
    fn render(&mut self) -> ui::Node {
        ui::column(ui::BoxOptions {
            background: Some(if self.clicks == 0 {
                0xff112233
            } else {
                0xff445566
            }),
            children: crate::nodes![ui::button(ui::ButtonOptions {
                key: Some("click".into()),
                text: "Click".into(),
                on_click: Some(ui::action(|s: &mut App| s.clicks += 1)),
                ..Default::default()
            })],
            ..Default::default()
        })
    }
    fn on_close_request(&mut self) -> bool {
        self.closes += 1;
        true
    }
}

struct Loop {
    core: Rc<RefCell<Runtime>>,
    window: Rc<Window>,
    table: ffi::ZantHost,
    renderer: Renderer,
    acquired: usize,
    scheduled: Option<i32>,
}

unsafe extern "C" fn begin(ctx: *mut c_void) -> *mut ffi::ZantCanvas {
    // SAFETY: draw passes the live loop for the synchronous call.
    let scene = unsafe { &mut *ctx.cast::<Loop>() };
    scene.acquired += 1;
    scene.renderer.begin(1.0).unwrap().handle().cast()
}

impl Loop {
    fn new(trace: Option<InputTrace>) -> Self {
        let core = Rc::new(RefCell::new(Runtime::init(
            App::default(),
            Default::default(),
        )));
        core.borrow_mut().input_trace = trace;
        let (host, table) = HostBox::new(RuntimeHost::boxed(core.clone()));
        let window = Rc::new(Window {
            handle: std::ptr::null_mut(),
            host,
            owned: false,
        });
        Self {
            core,
            window,
            table,
            renderer: Renderer::create_raster(160, 80).unwrap(),
            acquired: 0,
            scheduled: None,
        }
    }

    fn draw(&mut self) -> i32 {
        let t = self.table;
        // SAFETY: the table's owning window and the raster context are live.
        let result = unsafe {
            t.draw.unwrap()(
                t.userdata,
                Some(begin),
                std::ptr::from_mut(self).cast(),
                160.0,
                80.0,
                1.0,
            )
        };
        if result > 0 {
            self.renderer.end();
        }
        // SAFETY: same callback table. Mirror the native one-shot scheduler.
        unsafe {
            let delay = t.next_frame_delay.unwrap()(t.userdata);
            self.scheduled = (delay >= 0).then_some(delay);
            t.frame_done.unwrap()(t.userdata, i32::from(result > 0), i32::from(delay >= 0), -1);
        }
        result
    }

    fn event(&self, kind: i32) -> i32 {
        // SAFETY: POD event, no text or other borrowed data.
        let mut event: Event = unsafe { std::mem::zeroed() };
        event.type_ = kind;
        event.button = pointer_button::LEFT;
        event.x = 12.0;
        event.y = 12.0;
        // SAFETY: the table and event are live until the callback returns.
        unsafe { self.table.event.unwrap()(self.table.userdata, &event) }
    }
}

#[test]
fn busy_draw_preserves_frame_retries_and_pairs_pointer_events() {
    let mut scene = Loop::new(None);
    assert_eq!(scene.draw(), 1);
    let before = scene.renderer.pixel_at(155, 75);
    assert_eq!(before, Some(0xff112233));
    scene.event(event_type::POINTER_DOWN);
    let core = scene.core.clone();
    let held = core.borrow_mut();
    assert_eq!(scene.draw(), -1);
    assert_eq!(scene.acquired, 1);
    assert_eq!(scene.renderer.pixel_at(155, 75), before);
    assert_eq!(
        scene.window.frame_counters(),
        FrameCounters {
            begin: 2,
            host_drew: 1,
            borrow_failed: 1,
            present: 1,
            redraw_scheduled: 1
        }
    );
    drop(held);
    scene.event(event_type::POINTER_UP);
    assert_eq!(core.borrow_mut().app_state_mut::<App>().clicks, 1);
    assert!(core.borrow().pointer_capture.is_none());
    assert!(scene.scheduled.take().is_some());
    assert_eq!(scene.draw(), 1);
    assert_eq!(scene.renderer.pixel_at(155, 75), Some(0xff445566));
    assert_eq!(scene.window.frame_counters().present, 2);
    assert_eq!(scene.window.frame_counters().borrow_failed, 1);
}

#[test]
fn unavailable_canvas_is_distinct_from_a_busy_window() {
    unsafe extern "C" fn unavailable(_: *mut c_void) -> *mut ffi::ZantCanvas {
        std::ptr::null_mut()
    }
    let first = Loop::new(None);
    let mut second = Loop::new(None);
    let t = first.table;
    // SAFETY: the table is live and the stub ignores its context.
    unsafe {
        assert_eq!(
            t.draw.unwrap()(
                t.userdata,
                Some(unavailable),
                std::ptr::null_mut(),
                160.0,
                80.0,
                1.0
            ),
            0
        );
        t.frame_done.unwrap()(t.userdata, 0, 0, -1);
    }
    assert_eq!(second.draw(), 1);
    assert_eq!(second.window.frame_counters().present, 1);
    assert_eq!(
        first.window.frame_counters(),
        FrameCounters {
            begin: 1,
            ..Default::default()
        }
    );
}

struct Stalled {
    release: Receiver<()>,
    entered: Option<Sender<()>>,
    exited: Sender<()>,
}
impl std::io::Write for Stalled {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if let Some(tx) = self.entered.take() {
            assert!(bytes.starts_with(b"[trace]"));
            tx.send(()).unwrap();
            // Hold the worker inside write while the UI fills the queue.
            self.release.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        Err(std::io::ErrorKind::WouldBlock.into())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl Drop for Stalled {
    fn drop(&mut self) {
        let _ = self.exited.send(());
    }
}

#[test]
fn stalled_trace_allows_drawing_close_and_hot_release() {
    let (done, finish) = channel();
    let ui = std::thread::spawn(move || {
        for hot in [false, true] {
            let (entered, ready) = channel();
            let (resume, release) = channel();
            let (exited, stopped) = channel();
            let trace = InputTrace::new(DiagnosticOutput::with_sink(Stalled {
                release,
                entered: Some(entered),
                exited,
            }));
            let mut scene = Loop::new(Some(trace));
            scene.draw();
            ready.recv_timeout(Duration::from_secs(3)).unwrap();
            // UI processing must finish before the first write returns.
            for _ in 0..64 {
                scene.event(event_type::POINTER_DOWN);
                scene.event(event_type::POINTER_UP);
                assert_eq!(scene.draw(), 1);
            }
            assert_eq!(scene.window.frame_counters().present, 65);
            assert_eq!(scene.core.borrow_mut().app_state_mut::<App>().clicks, 64);
            // The sink now reports a full pipe until shutdown.
            resume.send(()).unwrap();
            if hot {
                window::register(&scene.core);
                scene.core.borrow_mut().attach_window(scene.window.clone());
                drop(scene);
                window::release_app();
                window::assert_app_released();
            } else {
                assert_eq!(scene.event(event_type::WINDOW_CLOSE_REQUEST), 0);
                assert_eq!(scene.core.borrow_mut().app_state_mut::<App>().closes, 1);
                scene.event(event_type::WINDOW_CLOSE);
                drop(scene);
            }
            stopped
                .try_recv()
                .expect("diagnostic worker joined before return");
        }
        done.send(()).unwrap();
    });
    finish
        .recv_timeout(Duration::from_secs(10))
        .expect("UI or worker stalled");
    ui.join().unwrap();
}
