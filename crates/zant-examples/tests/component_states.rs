//! Run each control through the real hit-testing and painting paths. With
//! ZANT_COMPONENT_SNAPSHOT_DIR set, emit a contact sheet per theme and viewport. Columns:
//! rest, hover, down, released, keyboard focus (where focusable).
use zant::core::events::{Event, PointerEvent};
use zant::core::geometry::Rect;
use zant::core::node::NodeData;
use zant::motion::motion;
use zant::renderer::renderer::Renderer;
use zant::renderer::text::{Style, TextLayout};
use zant::runtime::Runtime;
use zant::theme::{
    apple_dark, apple_light,
    tokens::{ant_dark, ant_light},
};
use zant_examples::components_app::{ComponentsApp, run_options};

const CONTROLS: &[&str] = &[
    "btn-primary",
    "btn-default",
    "btn-text",
    "btn-link",
    "btn-disabled",
    "btn-small",
    "btn-large",
    "icon-btn",
    "link",
    "btn-danger-primary",
    "btn-danger-default",
    "btn-danger-text",
    "btn-danger-link",
    "btn-danger-disabled",
    "btn-loading-primary",
    "btn-loading-default",
    "btn-loading-danger",
    "btn-loading-icon",
    "btn-block",
    "input",
    "input-password",
    "checkbox",
    "switch",
    "slider",
    "radio-0",
    "radio-1",
    "radio-2",
    "select",
    "segmented-0-hit",
    "segmented-1-hit",
    "segmented-2-hit",
    "tabs-0",
    "tabs-1",
    "progress-more",
    "tooltip-btn",
    "menu-btn",
    "modal-btn",
    "message-btn",
    "dark-btn",
    "track",
    "widget-append",
];

fn draw(rt: &mut Runtime, r: &mut Renderer) {
    let c = r.begin(1.0).unwrap();
    rt.render_frame(c, r.width() as f32, r.height() as f32, 1.0);
    r.end();
}

#[test]
fn component_states() {
    let dir = std::env::var_os("ZANT_COMPONENT_SNAPSHOT_DIR").map(std::path::PathBuf::from);
    let profile = std::env::var_os("ZANT_COMPONENT_FRAMES").is_some();
    motion::set_enabled(profile);
    let mut reference = std::collections::HashMap::new();
    for (w, h, suffix) in [
        (1100, 820, ""),
        (900, 600, "-small"),
        (420, 620, "-stacked"),
    ] {
        let mut r = Renderer::create_raster(w, h).unwrap();
        let cell = 216;
        let row_height = 52;
        for (dark, name, theme, ant) in [
            (false, "light", apple_light(), false),
            (true, "dark", apple_dark(), false),
            (false, "ant-light", ant_light(), true),
            (true, "ant-dark", ant_dark(), true),
        ] {
            let mut sheet =
                Renderer::create_raster(164 + cell * 5, row_height * (1 + CONTROLS.len() as u32))
                    .unwrap();
            let canvas = sheet.begin(1.0).unwrap();

            canvas.clear(theme.color_bg_container);
            let label = |text: &str, x: f32, y: f32| {
                let layout = TextLayout::init(
                    text,
                    Style {
                        font_size: 13.0,
                        color: theme.color_text,
                        ..Default::default()
                    },
                    160.0,
                )
                .unwrap();
                layout.paint(canvas, x, y);
            };
            for (i, heading) in ["Rest", "Hover", "Press", "Release", "Key focus"]
                .iter()
                .enumerate()
            {
                label(heading, 164.0 + (i as f32 + 0.5) * cell as f32 - 20.0, 18.0);
            }
            for (row, &key) in CONTROLS.iter().enumerate() {
                let y = ((row as u32 + 1) * row_height) as f32;
                label(key, 12.0, y + 18.0);
                canvas.fill_rect(Rect::init(0.0, y, 1244.0, 1.0), theme.color_split);
                let mut rt = scene(&mut r, dark, ant, key);
                assert_eq!(rt.tree.theme, theme);
                let id = rt.find_key(key).unwrap();
                let node = rt.tree.get(id);
                let b = node.bounds;
                let enabled = node.enabled;
                let focusable = node.focusable;
                let loading = matches!(&node.data, NodeData::Button(d) if d.loading);
                if key == "btn-text" {
                    let NodeData::Button(d) = &node.data else {
                        unreachable!()
                    };
                    let text_width = d.layout.as_ref().unwrap().metrics().longest_line;
                    assert!((b.width - text_width - 20.0).abs() < 0.1);
                }
                let p = PointerEvent {
                    x: b.x + b.width / 2.0,
                    y: b.y + b.height / 2.0,
                    ..Default::default()
                };
                assert!(
                    b.x >= 0.0 && b.right() <= w as f32 && b.y >= 0.0 && b.bottom() <= h as f32,
                    "{w} {key} {b:?}"
                );
                if enabled && !loading {
                    assert_eq!(rt.tree.hit_test(p.x, p.y), Some(id), "{key}");
                }
                for state in 0..5 {
                    if state == 4 {
                        if !(enabled && focusable) {
                            continue;
                        }
                        rt = scene(&mut r, dark, ant, key);
                    }
                    let start = std::time::Instant::now();
                    match state {
                        1 => {
                            rt.dispatch(Event::PointerMove(p));
                        }
                        2 => {
                            rt.dispatch(Event::PointerDown(p));
                        }
                        3 => {
                            rt.dispatch(Event::PointerUp(p));
                        }
                        4 => {
                            rt.tree.keyboard_modality = true;
                            rt.tree.set_focus(rt.find_key(key));
                        }
                        _ => {}
                    }
                    draw(&mut rt, &mut r);
                    if profile {
                        let mut times = vec![start.elapsed().as_secs_f64() * 1000.0];
                        for _ in 1..24 {
                            NOW.set(NOW.get() + 17);
                            let t = std::time::Instant::now();
                            draw(&mut rt, &mut r);
                            times.push(t.elapsed().as_secs_f64() * 1000.0);
                        }
                        times.sort_by(f64::total_cmp);
                        println!(
                            "frame {w} {name} {key} {state} {:.3} {:.3} {:.3} {}",
                            times.iter().sum::<f64>() / 24.0,
                            times[22],
                            times[23],
                            times.iter().filter(|&&v| v > 16.67).count()
                        );
                    }
                    let current = rt.tree.get(rt.find_key(key).unwrap());
                    let rect = current.bounds;
                    assert_eq!(rect.height, b.height, "{w} {key} {state}");
                    if key == "btn-block" {
                        let column = if w == 420 {
                            w as f32 - 48.0
                        } else {
                            (w as f32 - 64.0) / 2.0
                        };
                        assert_eq!(rect.width, column - 32.0);
                    }
                    if key == "widget-append" {
                        assert_eq!(rect.width, w as f32 - 80.0);
                    }
                    let fixed = !matches!(key, "btn-block" | "widget-append");
                    let style = (current.visual, rect.height, fixed.then_some(rect.width));
                    let expected = reference.entry((name, key, state)).or_insert(style);
                    assert_eq!(*expected, style, "{w} {key} {state}");
                    if state == 3 {
                        assert!(rt.pointer_capture.is_none(), "{key}");
                        let overlays: &[&str] = match key {
                            "menu-btn" => &["menu", "menu-new", "menu-disabled", "menu-delete"],
                            "modal-btn" => &[
                                "modal-card",
                                "modal-close",
                                "modal-ok",
                                "modal-shortcuts-g1",
                            ],
                            "message-btn" => &["message"],
                            _ => &[],
                        };
                        for overlay in overlays {
                            let rect = rt.tree.bounds(
                                rt.find_key(overlay)
                                    .unwrap_or_else(|| panic!("missing {overlay}")),
                            );
                            assert!(
                                rect.x >= 0.0
                                    && rect.y >= 0.0
                                    && rect.right() <= w as f32
                                    && rect.bottom() <= h as f32,
                                "{w} {overlay} {rect:?}"
                            );
                        }
                        if !enabled || loading {
                            assert!(
                                rt.app_state_mut::<ComponentsApp>().last_event().is_none(),
                                "{key}"
                            );
                        }
                        if let Some(dir) = &dir
                            && matches!(key, "menu-btn" | "modal-btn" | "message-btn" | "select")
                        {
                            let path = dir.join(format!("{name}-{key}{suffix}.png"));
                            assert!(r.write_png(path.to_str().unwrap()));
                        }
                    }
                    if state == 4 {
                        let id = rt.find_key(key).unwrap();
                        assert_eq!(rt.tree.focused, Some(id), "{key}");
                        match &rt.tree.get(id).data {
                            NodeData::Button(d) => assert!(d.focus_visible, "{key}"),
                            NodeData::Toggle(d) => assert!(d.focus_visible, "{key}"),
                            NodeData::Select(d) => assert!(d.focused, "{key}"),
                            NodeData::Input(d) => assert!(d.focused, "{key}"),
                            _ => {}
                        }
                    }
                    if dir.is_some() {
                        let x = 164.0 + (state * cell) as f32;

                        let width = cell as f32;
                        let height = row_height as f32;
                        let scale = ((width - 12.0) / b.width).min(1.0);
                        let half_height = (b.height * 0.5 + 5.0) * scale;
                        let half_width = (b.width * scale / 2.0 + 6.0).min(width / 2.0);
                        canvas.save();
                        canvas.clip_rect(Rect::init(
                            x + width / 2.0 - half_width,
                            y + height / 2.0 - half_height,
                            2.0 * half_width,
                            2.0 * half_height,
                        ));
                        canvas.translate(
                            x + width / 2.0 - p.x * scale,
                            y + height / 2.0 - p.y * scale,
                        );
                        canvas.scale(scale, scale);
                        rt.render_frame(canvas, w as f32, h as f32, 1.0);
                        canvas.restore();
                    }
                }
            }
            sheet.end();
            if let Some(dir) = &dir {
                let path = dir.join(format!("states-{name}{suffix}.png"));
                assert!(sheet.write_png(path.to_str().unwrap()));
            }
        }
    }
}

thread_local! { static NOW: std::cell::Cell<i64> = const { std::cell::Cell::new(1000) }; }

fn scene(r: &mut Renderer, dark: bool, ant: bool, key: &str) -> Runtime {
    NOW.set(1000);
    let app = ComponentsApp::new(dark, false, true);
    let app = if ant { app.ant() } else { app };
    let mut rt = Runtime::init(
        if r.width() == 420 { app.stacked() } else { app },
        run_options(),
    );
    rt.clock = || NOW.get();
    draw(&mut rt, r);
    let b = rt.tree.bounds(rt.find_key(key).unwrap());
    if b.bottom() > r.height() as f32 - 8.0 {
        let page = rt.find_key("page").unwrap();
        assert!(
            rt.tree
                .scroll_by(page, (b.y - r.height() as f32 / 2.0).round())
        );
        draw(&mut rt, r);
    }
    rt
}
