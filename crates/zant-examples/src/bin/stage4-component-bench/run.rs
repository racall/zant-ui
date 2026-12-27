use crate::scene::{Kind::*, *};
use std::{cell::Cell, path::PathBuf, time::Instant};
use zant::{
    core::{
        events::{Event, Key, KeyEvent, PointerEvent},
        node::NodeData,
    },
    renderer::renderer::Renderer,
    runtime::Runtime,
    ui,
};

// Advance gesture physics independently of wall-clock sampling and PNG writes.
thread_local! { static CLOCK: Cell<i64> = const { Cell::new(1000) }; }

#[derive(Default)]
pub struct Samples {
    pub times: Vec<f64>,
    pub idle: u32,
    pub idle_frames: usize,
    pub passes: u32,
    pub allocations: u32,
    pub downs: usize,
    pub ups: usize,
    pub shots: Vec<String>,
}
struct Run {
    rt: Runtime,
    r: Renderer,
    data: Samples,
    dir: PathBuf,
    name: String,
    held: bool,
}
impl Run {
    fn values(&self) -> Values {
        self.rt.app_state_mut::<Scene>().values
    }
    fn point(&self, k: Kind) -> PointerEvent {
        let v = self.values();
        let key = match k {
            Button => "button",
            Switch => "switch",
            Slider => "slider",
            Segmented => {
                if v.segment == 0 {
                    "segmented-1-hit"
                } else {
                    "segmented-0-hit"
                }
            }
            Tabs => {
                if v.tab == 0 {
                    "tab-1"
                } else {
                    "tab-0"
                }
            }
            Dropdown => "select",
            Modal => {
                if v.open {
                    "modal-close"
                } else {
                    "open"
                }
            }
        };
        let b = self
            .rt
            .tree
            .get(
                self.rt
                    .find_key(key)
                    .unwrap_or_else(|| panic!("missing {key}")),
            )
            .bounds;
        PointerEvent {
            x: b.x
                + b.width
                    * if k == Slider {
                        if v.level == 100. { 0.01 } else { 0.99 }
                    } else {
                        0.5
                    },
            y: b.y + b.height * 0.5,
            ..Default::default()
        }
    }
    fn frame(&mut self, event: Option<Event>, idle: bool) {
        CLOCK.set(CLOCK.get() + 16);
        let start = Instant::now();
        if let Some(e) = event {
            match &e {
                Event::PointerDown(_) => {
                    assert!(!self.held);
                    self.held = true;
                    self.data.downs += 1;
                }
                Event::PointerUp(_) => {
                    assert!(self.held);
                    self.held = false;
                    self.data.ups += 1;
                }
                Event::WindowResize(_) => assert!(self.r.resize(800, 720)),
                _ => {}
            }
            self.rt.dispatch(e);
        }
        self.rt.tree.mark_layout_dirty();
        let c = self.r.begin(2.).unwrap();
        let before = c.glass_stats();
        self.rt.render_frame(
            c,
            self.r.width() as f32 / 2.,
            self.r.height() as f32 / 2.,
            2.,
        );
        let after = c.glass_stats();
        self.r.end();
        self.data.times.push(start.elapsed().as_secs_f64() * 1000.);
        assert!(after.ready, "native glass unavailable");
        self.data.passes += after.passes - before.passes;
        self.data.allocations += after.allocations - before.allocations;
        if idle {
            self.data.idle += after.allocations - before.allocations;
            self.data.idle_frames += 1;
        }
    }
    fn wait(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(None, false)
        }
    }
    fn send(&mut self, e: Event) {
        self.frame(Some(e), false)
    }
    fn key(&mut self, key: Key, idle: bool) {
        self.frame(
            Some(Event::KeyDown(KeyEvent {
                key,
                modifiers: Default::default(),
                repeat: false,
            })),
            idle,
        );
    }
    fn shot(&mut self, label: &str) {
        let file = format!("shots/{}-{label}.png", self.name);
        assert!(self.r.write_png(self.dir.join(&file).to_str().unwrap()));
        self.data.shots.push(file);
    }
    fn clean(&self) {
        assert!(
            self.rt.pointer_capture.is_none()
                && self.rt.pressed_button.is_none()
                && self.rt.pressed_toggle.is_none()
        );
    }
    fn focus(&mut self, idle: bool) {
        self.key(Key::Tab, idle);
        assert!(self.rt.tree.keyboard_modality);
        assert!(
            match &self.rt.tree.focused_node().expect("Tab focus").data {
                NodeData::Button(d) => d.focus_visible,
                NodeData::Slider(d) => d.focus_visible,
                NodeData::Toggle(d) => d.focus_visible,
                NodeData::Select(d) => d.focused,
                _ => false,
            }
        );
    }
    fn exercise(&mut self, k: Kind, rapid: bool, shots: bool) {
        let initial = self.values();
        let p = self.point(k);
        self.send(Event::PointerMove(p));
        self.send(Event::PointerDown(p));
        assert!(!self.rt.tree.keyboard_modality);
        if !rapid {
            self.wait(7);
            if shots {
                self.shot("pressed")
            }
        }
        self.send(Event::PointerUp(p));
        self.clean();
        let v = self.values();
        match k {
            Button => assert_eq!(v.clicks, initial.clicks + 1),
            Switch => assert_ne!(v.checked, initial.checked),
            Slider => assert_eq!(v.level, if initial.level == 100. { 0. } else { 100. }),
            Segmented => assert_eq!(v.segment, 1 - initial.segment),
            Tabs => assert_eq!(v.tab, 1 - initial.tab),
            Dropdown => {
                assert!(self.rt.open_select.is_some());
                if !rapid {
                    self.wait(12);
                    if shots {
                        self.shot("menu")
                    }
                }
                self.key(Key::Down, false);
                assert_eq!(self.values().choice, 1 - initial.choice);
                self.key(Key::Escape, false);
                assert!(self.rt.open_select.is_none());
            }
            Modal => {
                assert!(v.open);
                self.wait(if rapid { 2 } else { 20 });
                if shots {
                    self.shot("dialog")
                }
                let close = self.point(k);
                self.send(Event::PointerMove(close));
                self.send(Event::PointerDown(close));
                self.send(Event::PointerUp(close));
                assert!(!self.values().open);
                self.clean();
            }
        }
    }
    fn interrupt(&mut self, k: Kind, oob: bool) {
        if k == Modal && !self.values().open {
            let p = self.point(k);
            self.send(Event::PointerDown(p));
            self.send(Event::PointerUp(p));
            self.wait(18);
        }
        let p = self.point(k);
        let far = PointerEvent {
            x: -60.,
            y: -40.,
            ..p
        };
        self.send(Event::PointerDown(p));
        self.wait(2);
        self.send(Event::PointerMove(PointerEvent { x: p.x - 85., ..p }));
        self.shot("drag");
        if oob {
            self.send(Event::PointerMove(far));
            self.send(Event::PointerUp(far));
            self.clean();
            self.send(Event::WindowResize(zant::core::events::WindowResize {
                width: 400.,
                height: 360.,
                dpr: 2.,
            }));
            let p = self.point(k);
            self.send(Event::PointerDown(p));
            self.send(Event::PointerMove(PointerEvent { x: p.x + 15., ..p }));
            if matches!(k, Switch | Slider | Segmented | Tabs) {
                assert!(self.rt.pointer_capture.is_some())
            }
            self.send(Event::WindowBlur);
            self.clean();
            assert!(self.rt.tree.focused.is_none() && self.rt.open_select.is_none());
            self.send(Event::PointerUp(far));
            self.clean();
            self.send(Event::WindowFocus);
            self.focus(false);
            self.wait(14);
            self.shot("keyboard");
        } else {
            self.send(Event::PointerMove(PointerEvent { x: p.x + 18., ..p }));
            self.send(Event::PointerMove(p));
            self.send(Event::PointerUp(p));
            self.clean();
        }
    }
}

pub fn measure(scene: Scene, scenario: &str, dir: PathBuf) -> Samples {
    let k = scene.kind;
    let mut rt = Runtime::init(scene, ui::RunOptions::default());
    rt.clock = || CLOCK.get();
    let mut run = Run {
        rt,
        r: Renderer::create_raster(960, 880).unwrap(),
        data: Samples::default(),
        dir,
        name: format!("{k:?}-{scenario}"),
        held: false,
    };
    run.frame(None, true);
    run.frame(Some(Event::PointerMove(run.point(k))), true);
    run.focus(true);
    for disabled in [true, false] {
        run.rt.app_state_mut::<Scene>().disabled = disabled;
        run.rt.invalidate();
        run.frame(None, true);
    }
    run.frame(Some(Event::PointerMove(run.point(k))), true);
    match scenario {
        "multi_control_screen" => {
            for other in ALL {
                run.exercise(other, false, other == k);
            }
        }
        "rapid_click_burst" => {
            for i in 0..10 {
                run.exercise(k, i != 9, i == 9);
            }
        }
        "midflight_interrupt_drag" | "oob_drag_resize_blur" => {
            run.exercise(k, false, false);
            run.wait(28);
            run.interrupt(k, scenario.starts_with("oob"));
        }
        _ => run.exercise(k, false, true),
    }
    run.wait(61usize.saturating_sub(run.data.times.len()));
    run.clean();
    assert_eq!(run.data.downs, run.data.ups);
    assert_eq!(run.data.idle, 0);
    if matches!(k, Switch | Slider | Segmented | Tabs | Modal) {
        assert!(run.data.passes > 0, "no native glass passes for {k:?}");
    }
    run.data
}
