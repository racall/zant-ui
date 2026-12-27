//! Live component endpoints. Every cell has its own focus and pointer capture.
use crate::core::{
    events::{Event, Key, KeyEvent, PointerEvent},
    node::{ButtonSize, ButtonType, Icon},
};
use crate::flex::{Align, Justify};
use crate::renderer::renderer::Renderer;
use crate::runtime::Runtime;
use crate::theme::{Theme, apple_dark, apple_light};
use crate::ui::{self, BoxOptions, Node};
use std::cell::Cell;

thread_local! {static NOW:Cell<i64>=const{Cell::new(0)};}
const TARGETS: [&str; 7] = [
    "save",
    "switch",
    "slider",
    "period-0-hit",
    "tabs-0",
    "sort",
    "keep",
];
pub(super) const W: f32 = 184.;
pub(super) const H: f32 = 104.;

struct Sample(usize, usize);
impl ui::App for Sample {
    fn render(&mut self) -> Node {
        let Self(row, state) = *self;
        let active = state == 3;
        let disabled = state == 5;
        let button = |id: &'static str, label: &'static str, width, prominent, icon| {
            ui::button(ui::ButtonOptions {
                key: Some(id.into()),
                text: label.into(),
                width: Some(width),
                icon,
                size: ButtonSize::Small,
                variant: if prominent {
                    ButtonType::Primary
                } else {
                    ButtonType::Default
                },
                disabled,
                ..Default::default()
            })
        };
        let child = match row {
            0 => button(
                "save",
                if active { "Saved" } else { "Save" },
                if active { 85. } else { 75. },
                active,
                if active { Icon::Check } else { Icon::Plus },
            ),
            1 => ui::r#switch(ui::ToggleOptions {
                key: Some("switch".into()),
                checked: active || state == 4,
                disabled,
                ..Default::default()
            }),
            2 => ui::slider(ui::SliderOptions {
                key: Some("slider".into()),
                width: Some(136.),
                value: if active { 78. } else { 36. },
                disabled,
                ..Default::default()
            }),
            3 => ui::segmented(ui::SegmentedOptions {
                key: Some("period".into()),
                item_width: Some(65.),
                height: 24.,
                selected: usize::from(active),
                disabled,
                options: ["Day", "Week"]
                    .map(|s| ui::SegmentedOption {
                        label: s.into(),
                        ..Default::default()
                    })
                    .into(),
                ..Default::default()
            }),
            4 => ui::tabs(ui::TabsOptions {
                key: Some("tabs".into()),
                active: usize::from(active),
                disabled,
                items: ["Home", "Saved"]
                    .map(|s| ui::TabItem {
                        label: s.into(),
                        content: ui::row(BoxOptions::default()),
                    })
                    .into(),
                ..Default::default()
            }),
            5 if active => ui::dropdown_menu(ui::MenuOptions {
                width: 128.,
                items: vec![
                    ui::MenuItem {
                        label: "Name".into(),
                        selected: true,
                        icon: Icon::Check,
                        ..Default::default()
                    },
                    ui::MenuItem {
                        label: "Date".into(),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            5 => button("sort", "Sort by", 110., false, Icon::ChevronDown),
            _ => ui::sheet(
                ui::column(BoxOptions {
                    width: Some(144.),
                    height: Some(74.),
                    gap: 8.,
                    justify: Justify::Center,
                    align_items: Align::Center,
                    children: vec![
                        ui::text(
                            "Keep edits?",
                            ui::TextOptions {
                                size: 13.,
                                weight: crate::renderer::text::Weight::Semibold,
                                ..Default::default()
                            },
                        ),
                        ui::row(BoxOptions {
                            gap: 8.,
                            children: vec![
                                button("cancel", "Cancel", 60., false, Icon::None),
                                button("keep", "Keep", 52., active, Icon::None),
                            ],
                            ..Default::default()
                        }),
                    ],
                    ..Default::default()
                }),
                if disabled {
                    ui::SheetState::Disabled
                } else if active {
                    ui::SheetState::Presented
                } else {
                    ui::SheetState::Inline
                },
            ),
        };
        ui::row(BoxOptions {
            background: Some(0),
            align_items: Align::Center,
            justify: Justify::Center,
            children: vec![child],
            ..Default::default()
        })
    }
}

pub(super) fn scene(theme: Theme, row: usize, state: usize, drag: bool) -> Runtime {
    let mut rt = Runtime::init(
        Sample(row, state),
        ui::RunOptions {
            theme,
            ..Default::default()
        },
    );
    rt.clock = || NOW.get();
    let mut r = Renderer::create_raster(W as u32, H as u32).unwrap();
    let mut frame = |rt: &mut Runtime| {
        NOW.set(NOW.get() + 17);
        let c = r.begin(1.).unwrap();
        rt.render_frame(c, W, H, 1.);
        let stats = c.glass_stats();
        r.end();
        stats
    };
    frame(&mut rt);
    if state == 3 && row == 5 {
        for _ in 0..24 {
            frame(&mut rt);
        }
        return rt;
    }
    let id = rt.find_key(TARGETS[row]).unwrap();
    let b = rt.tree.bounds(id);
    let p = PointerEvent {
        x: b.x + b.width * if row == 2 { 0.38 } else { 0.5 },
        y: b.y + b.height * 0.5,
        ..Default::default()
    };
    if state == 4 {
        for _ in 0..3 {
            rt.dispatch(Event::KeyDown(KeyEvent {
                key: Key::Tab,
                modifiers: Default::default(),
                repeat: false,
            }));
            if rt.tree.focused == Some(id) {
                break;
            }
        }
        assert_eq!(rt.tree.focused, Some(id));
    } else if matches!(state, 1 | 2 | 5) {
        rt.dispatch(Event::PointerMove(p));
        if state != 1 {
            rt.dispatch(Event::PointerDown(p));
            if drag {
                rt.dispatch(Event::PointerMove(PointerEvent {
                    x: p.x + if row == 1 { 13. } else { 38. },
                    ..p
                }));
            }
        }
    }
    if state == 5 {
        assert!(!rt.tree.get(id).enabled);
        assert!(rt.pointer_capture.is_none());
    }
    let mut stats = frame(&mut rt);
    for _ in 0..75 {
        if !rt.any_animation {
            break;
        }
        stats = frame(&mut rt);
    }
    if matches!(state, 0 | 1 | 4 | 5) {
        assert_eq!(
            (stats.allocations, stats.passes, stats.layers),
            (0, 0, 0),
            "row {row} state {state}"
        );
    }
    if state == 2 && (1..=4).contains(&row) && stats.ready && crate::motion::motion::enabled() {
        assert!(stats.passes > 0 && stats.allocations > 0, "row {row}");
    }
    rt
}

#[test]
fn idle_frames_allocate_no_glass_and_run_no_shaders() {
    for theme in [apple_light(), apple_dark()] {
        for row in 0..7 {
            for state in [0, 1, 4, 5] {
                scene(theme, row, state, false);
            }
        }
    }
}

#[test]
fn pressed_and_dragged_lenses_are_live() {
    for theme in [apple_light(), apple_dark()] {
        for row in 1..=4 {
            for drag in [false, true] {
                scene(theme, row, 2, drag);
            }
        }
    }
}
