//! Gesture tests use the real reconciler and a deterministic frame clock.
use super::Runtime;
use crate::core::events::{Event, Key, KeyEvent, PointerEvent};
use crate::core::node::{NodeData, RetainedNode};
use crate::renderer::renderer::Renderer;
use crate::ui::{self, App};
use std::cell::Cell;

thread_local! { static NOW: Cell<i64> = const { Cell::new(1000) }; }

#[derive(Default)]
struct Form {
    checked: bool,
    selected: usize,
    level: f32,
    disabled: bool,
    changes: usize,
    modal: bool,
}

impl App for Form {
    fn render(&mut self) -> ui::Node {
        ui::column(ui::BoxOptions {
            children: crate::nodes![
                ui::button(ui::ButtonOptions {
                    key: Some("press".into()),
                    text: "Press".into(),
                    ..Default::default()
                }),
                ui::r#switch(ui::ToggleOptions {
                    key: Some("switch".into()),
                    checked: self.checked,
                    disabled: self.disabled,
                    on_change: Some(ui::bool_action(|s: &mut Form, v| {
                        s.checked = v;
                        s.changes += 1;
                    })),
                    ..Default::default()
                }),
                ui::segmented(ui::SegmentedOptions {
                    selected: self.selected,
                    options: ["A", "Longer label", "C"]
                        .into_iter()
                        .map(|label| ui::SegmentedOption {
                            label: label.into(),
                            ..Default::default()
                        })
                        .collect(),
                    on_change: Some(ui::index_action(|s: &mut Form, v| {
                        s.selected = v;
                        s.changes += 1;
                    })),
                    ..Default::default()
                }),
                ui::styled(
                    ui::slider(ui::SliderOptions {
                        key: Some("slider".into()),
                        value: self.level,
                        min: -1.0,
                        max: 1.0,
                        step: 0.25,
                        disabled: self.disabled,
                        on_change: Some(ui::number_action(|s: &mut Form, v| {
                            s.level = v as f32;
                            s.changes += 1;
                        })),
                        ..Default::default()
                    }),
                    ui::Style {
                        width: Some(218.0),
                        background: Some(0xff123456),
                        ..Default::default()
                    }
                ),
                self.modal.then(|| ui::modal(ui::ModalOptions {
                    width: Some(240.0),
                    content: ui::text("Settings", Default::default()),
                    title: "Settings".into(),
                    on_close: Some(ui::action(|s: &mut Form| s.modal = false)),
                    ..Default::default()
                }))
            ],
            ..Default::default()
        })
    }
}

struct Scene(Runtime, Renderer);
impl Scene {
    fn new() -> Self {
        let mut runtime = Runtime::init(Form::default(), ui::RunOptions::default());
        runtime.clock = || NOW.get();
        let mut s = Self(runtime, Renderer::create_raster(400, 300).unwrap());
        s.frame();
        s
    }
    fn node(&self, k: &str) -> &RetainedNode {
        self.0.tree.get(self.0.find_key(k).unwrap())
    }
    fn point(&self, k: &str) -> PointerEvent {
        let b = self.node(k).bounds;
        PointerEvent {
            x: b.x + b.width * 0.5,
            y: b.y + b.height * 0.5,
            ..Default::default()
        }
    }
    fn frame(&mut self) {
        NOW.set(NOW.get() + 16);
        let canvas = self.1.begin(1.0).unwrap();
        self.0.render_frame(canvas, 400.0, 300.0, 1.0);
        self.1.end();
    }
    fn settle(&mut self) {
        for _ in 0..90 {
            self.frame();
            if !self.0.any_animation {
                break;
            }
        }
        assert!(self.0.tree.animating.is_empty());
        assert!(!self.0.needs_build);
        assert_eq!(self.0.next_delay_ms, -1);
    }
    fn key(&mut self, key: Key) {
        self.0.dispatch(Event::KeyDown(KeyEvent {
            key,
            modifiers: Default::default(),
            repeat: false,
        }));
        self.frame();
    }
    fn thumb(&self, k: &str) -> &crate::motion::track::Track {
        match &self.node(k).data {
            NodeData::Slider(d) => &d.thumb,
            NodeData::Container(d) => d.segment.as_ref().unwrap(),
            NodeData::Toggle(d) => d.thumb.as_ref().unwrap(),
            _ => panic!("no thumb"),
        }
    }
}

#[test]
fn button_press_and_release_settle_without_idle_frames() {
    let mut s = Scene::new();
    let p = s.point("press");
    let progress = |scene: &Scene| match &scene.node("press").data {
        NodeData::Button(d) => d.scale.spring.value(),
        _ => panic!(),
    };
    s.0.dispatch(Event::PointerDown(p));
    s.frame();
    assert!(
        progress(&s) > 0.0,
        "the first delayed frame reflects the press"
    );
    s.frame();
    assert!((0.0..1.0).contains(&progress(&s)) && progress(&s) > 0.0);
    s.settle();
    assert_eq!(progress(&s), 1.0);
    s.0.dispatch(Event::PointerUp(p));
    s.settle();
    assert_eq!(progress(&s), 0.0);
}

#[test]
fn switch_projects_short_flick_but_discards_stale_velocity() {
    for pause in [false, true] {
        let mut s = Scene::new();
        let mut p = s.point("switch");
        p.x = 11.0;
        s.0.dispatch(Event::PointerDown(p));
        s.frame();
        assert_eq!(s.0.pointer_capture, Some(s.node("switch").id));
        p.x += 5.0;
        s.0.dispatch(Event::PointerMove(p));
        s.frame();
        s.frame();
        assert!(s.thumb("switch").lifted() > 0.0);
        if pause {
            s.settle();
        }
        s.0.dispatch(Event::PointerUp(p));
        assert_eq!(s.0.app_state_mut::<Form>().checked, !pause);
        if !pause {
            assert!(s.thumb("switch").position.spring.velocity() > 0.0);
        }
        s.settle();
        assert_eq!(s.thumb("switch").value(), if pause { 0.0 } else { 1.0 });
        assert_eq!(s.thumb("switch").lifted(), 0.0);
    }
}

#[test]
fn segmented_tracks_unequal_widths_captures_outside_and_snaps_once() {
    let mut s = Scene::new();
    let p = s.point("segmented-0-hit");
    s.0.dispatch(Event::PointerDown(p));
    s.frame();
    let mid = s.point("segmented-1-hit");
    s.0.dispatch(Event::PointerMove(mid));
    s.settle();
    assert_eq!(s.thumb("segmented-thumb").value(), 1.0);
    assert_eq!(s.thumb("segmented-thumb").lifted(), 1.0);
    assert_eq!(s.0.app_state_mut::<Form>().changes, 0);
    let far = PointerEvent {
        x: 600.0,
        y: 400.0,
        ..p
    };
    s.0.dispatch(Event::PointerMove(far));
    s.0.dispatch(Event::PointerUp(far));
    assert_eq!(s.0.pointer_capture, None);
    s.settle();
    assert_eq!(s.0.app_state_mut::<Form>().selected, 2);
    assert_eq!(s.0.app_state_mut::<Form>().changes, 1);
    assert_eq!(s.thumb("segmented-thumb").value(), 2.0);
    assert_eq!(s.thumb("segmented-thumb").lifted(), 0.0);
    s.0.dispatch(Event::PointerDown(mid));
    s.0.dispatch(Event::PointerUp(mid));
    // Select it again before the indicator has reached it.
    s.frame();
    s.0.dispatch(Event::PointerDown(mid));
    s.0.dispatch(Event::PointerUp(mid));
    s.settle();
    assert_eq!(s.0.app_state_mut::<Form>().selected, 1);
}

#[test]
fn slider_capture_tracks_steps_keyboard_and_disabled_state() {
    let mut s = Scene::new();
    let mut p = s.point("slider");
    assert_eq!(s.node("slider").bounds.width, 218.0);
    assert_eq!(s.1.pixel_at(2, p.y as usize), Some(0xff123456));
    s.0.dispatch(Event::PointerDown(p));
    s.frame();
    p.x += 27.0;
    s.0.dispatch(Event::PointerMove(p));
    s.frame();
    s.frame();
    assert_eq!(s.0.app_state_mut::<Form>().level, 0.25);
    assert!(s.thumb("slider").value() > 0.5 && s.thumb("slider").value() < 0.625);
    p.x = 700.0;
    s.0.dispatch(Event::PointerMove(p));
    s.0.dispatch(Event::PointerUp(p));
    s.settle();
    assert_eq!(s.0.app_state_mut::<Form>().changes, 2);
    assert_eq!(s.thumb("slider").value(), 1.0);
    assert_eq!(s.thumb("slider").lifted(), 0.0);
    for (key, value) in [
        (Key::Left, 0.75),
        (Key::Home, -1.0),
        (Key::Up, -0.75),
        (Key::Right, -0.5),
        (Key::End, 1.0),
        (Key::Down, 0.75),
    ] {
        s.key(key);
        assert_eq!(s.0.app_state_mut::<Form>().level, value);
    }
    s.0.app_state_mut::<Form>().disabled = true;
    s.0.needs_build = true;
    s.frame();
    let p = s.point("slider");
    s.0.dispatch(Event::PointerDown(p));
    assert_eq!(s.0.pointer_capture, None);
    assert_eq!(s.0.tree.focused, None);
    s.0.dispatch(Event::PointerUp(p));
    assert_eq!(s.0.app_state_mut::<Form>().level, 0.75);
}

#[test]
fn blur_cancels_pending_selections() {
    for (key, thumb) in [("switch", "switch"), ("segmented-0-hit", "segmented-thumb")] {
        let mut s = Scene::new();
        let p = s.point(key);
        s.0.dispatch(Event::PointerDown(p));
        s.0.dispatch(Event::PointerMove(PointerEvent { x: 350.0, ..p }));
        s.frame();
        s.0.dispatch(Event::WindowBlur);
        s.settle();
        assert!(s.0.pointer_capture.is_none());
        assert_eq!(s.0.app_state_mut::<Form>().changes, 0);
        assert_eq!(s.thumb(thumb).value(), 0.0);
        assert_eq!(s.thumb(thumb).lifted(), 0.0);
    }
}

#[test]
fn escape_exits_modal_with_panel_spring_and_restores_focus() {
    let mut s = Scene::new();
    s.key(Key::Tab);
    let focus = s.0.tree.focused;
    s.0.app_state_mut::<Form>().modal = true;
    s.0.needs_build = true;
    s.frame();
    s.frame();
    let opacity = s.node("modal").anim.unwrap().fx.opacity;
    assert!(opacity > 0.0 && opacity < 1.0);
    assert!(s.node("modal-center").anim.unwrap().fx.scale_x < 1.0);
    s.settle();
    let overlay = s.node("modal").id;
    s.key(Key::Escape);
    assert!(s.0.tree.get(overlay).exiting);
    s.frame();
    assert!(s.node("modal-center").anim.unwrap().fx.scale_x < 1.0);
    s.settle();
    assert!(!s.0.tree.get(overlay).alive);
    assert!(s.0.find_key("modal").is_none());
    assert_eq!(s.0.tree.focused, focus);
}

#[test]
fn glass_is_transient_even_for_a_stationary_grab() {
    for key in ["switch", "slider", "segmented-0-hit"] {
        let mut s = Scene::new();
        let stats = |s: &mut Scene| {
            let counters = s.1.begin(1.0).unwrap().glass_stats();
            s.1.end();
            counters
        };
        assert_eq!(stats(&mut s).allocations, 0);
        let p = s.point(key);
        s.0.dispatch(Event::PointerDown(p));
        s.settle();
        let active = stats(&mut s);
        if active.ready {
            assert!(active.passes > 0, "{key}");
            assert!(active.allocations > 0);
        }
        s.0.dispatch(Event::PointerUp(p));
        s.settle();
        let rest = stats(&mut s);
        s.frame();
        assert_eq!(stats(&mut s).passes, rest.passes);
        assert_eq!(stats(&mut s).allocations, rest.allocations);
    }
}

#[test]
fn reopening_a_closing_modal_keeps_focus_off_the_page() {
    let mut s = Scene::new();
    s.key(Key::Tab);
    let focus = s.0.tree.focused.unwrap();
    for _ in 0..2 {
        s.0.app_state_mut::<Form>().modal = true;
        s.0.needs_build = true;
        s.settle();
        assert_ne!(s.0.tree.focused, Some(focus));
        s.key(Key::Escape);
        assert_eq!(s.0.tree.focused, Some(focus));
    }
    s.settle();
    assert_eq!(s.0.tree.focused, Some(focus));
}

#[test]
fn slider_sizing_respects_explicit_allocation_and_theme_in_order() {
    use crate::flex::{Align, Wrap};
    use crate::theme::{
        apple_dark, apple_light,
        tokens::{ant_dark, ant_light},
    };
    struct Sizing;
    impl App for Sizing {
        fn render(&mut self) -> ui::Node {
            let slider = |key: &'static str, style| {
                ui::styled(
                    ui::slider(ui::SliderOptions {
                        key: Some(key.into()),
                        ..Default::default()
                    }),
                    style,
                )
            };
            let percent = ui::Style {
                width: Some(99.0),
                height: Some(18.0),
                width_percent: Some(50.0),
                height_percent: Some(75.0),
                grow: Some(1.0),
                ..Default::default()
            };
            let row = |key, wrap| {
                ui::row(ui::BoxOptions {
                    width: Some(300.0),
                    height: Some(64.0),
                    align_items: Align::Stretch,
                    wrap,
                    children: crate::nodes![slider(key, percent.clone())],
                    ..Default::default()
                })
            };
            let panel = ui::column(ui::BoxOptions {
                width: Some(320.0),
                height: Some(400.0),
                children: crate::nodes![
                    slider("natural", Default::default()),
                    row("percent", Wrap::Nowrap),
                    row("wrapped", Wrap::Wrap),
                    ui::row(ui::BoxOptions {
                        width: Some(280.0),
                        height: Some(52.0),
                        align_items: Align::Stretch,
                        children: crate::nodes![slider(
                            "allocated",
                            ui::Style {
                                grow: Some(1.0),
                                ..Default::default()
                            }
                        )],
                        ..Default::default()
                    }),
                    slider(
                        "fixed",
                        ui::Style {
                            width: Some(190.0),
                            height: Some(21.0),
                            grow: Some(1.0),
                            ..Default::default()
                        }
                    ),
                    slider(
                        "absolute",
                        ui::Style {
                            absolute: Some(true),
                            height_percent: Some(10.0),
                            ..percent
                        }
                    )
                ],
                ..Default::default()
            });
            ui::column(ui::BoxOptions {
                children: crate::nodes![panel],
                ..Default::default()
            })
        }
    }
    for mut theme in [apple_light(), apple_dark(), ant_light(), ant_dark()] {
        for (token, expected) in [(24.0, 28.0), (38.0, 38.0)] {
            theme.control_height = token;
            let mut rt = Runtime::init(
                Sizing,
                ui::RunOptions {
                    theme,
                    ..Default::default()
                },
            );
            let mut renderer = Renderer::create_raster(400, 500).unwrap();
            rt.render_frame(renderer.begin(1.0).unwrap(), 400.0, 500.0, 1.0);
            renderer.end();
            for (key, w, h) in [
                ("natural", 160.0, expected),
                ("percent", 150.0, 48.0),
                ("wrapped", 150.0, 48.0),
                ("allocated", 280.0, 52.0),
                ("fixed", 190.0, 21.0),
                ("absolute", 160.0, 40.0),
            ] {
                let b = rt.tree.bounds(rt.find_key(key).unwrap());
                assert_eq!((b.width, b.height), (w, h), "{key}");
            }
        }
    }
}

mod cleanup;
