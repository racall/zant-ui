//! Deterministic offscreen checks of the same ComponentsApp as zant-components.
//! Set ZANT_COMPONENT_SNAPSHOT_DIR to an existing directory to keep the PNGs.
use zant::core::events::{Event, Key, KeyEvent, PointerEvent};
use zant::core::node::{ButtonData, NodeData};
use zant::motion::motion;
use zant::renderer::renderer::Renderer;
use zant::runtime::Runtime;
use zant::theme::{apple_dark, apple_light};
use zant_examples::components_app::{ComponentsApp, run_options};

fn frame(runtime: &mut Runtime, renderer: &mut Renderer) {
    let canvas = renderer.begin(1.0).unwrap();
    runtime.render_frame(
        canvas,
        renderer.width() as f32,
        renderer.height() as f32,
        1.0,
    );
    renderer.end();
}

fn button<'a>(runtime: &'a Runtime, key: &str) -> &'a ButtonData {
    let node = runtime.tree.get(runtime.find_key(key).unwrap());
    let NodeData::Button(data) = &node.data else {
        panic!("{key} is not a button")
    };
    data
}

#[test]
fn apple_components_paint_and_respond_at_default_and_minimum_size() {
    motion::set_enabled(false);
    let options = run_options().window;
    for (dark, name, expected) in [
        (false, "light", apple_light()),
        (true, "dark", apple_dark()),
    ] {
        for (width, height, suffix) in [
            (options.width, options.height, ""),
            (options.min_width, options.min_height, "-small"),
        ] {
            let mut runtime = Runtime::init(ComponentsApp::new(dark, false, true), run_options());
            let mut renderer = Renderer::create_raster(width as u32, height as u32).unwrap();
            frame(&mut runtime, &mut renderer);
            assert_eq!(runtime.tree.theme, expected);
            assert_eq!(renderer.pixel_at(2, 2), Some(expected.color_bg_base));
            let primary = runtime.tree.get(runtime.find_key("btn-primary").unwrap());
            assert_eq!(primary.visual.radius, expected.border_radius);
            let bounds = primary.bounds;
            let x = bounds.x + 8.0;
            let y = bounds.y + bounds.height * 0.5;
            let sample = |renderer: &Renderer| renderer.pixel_at(x as usize, y as usize).unwrap();
            assert_eq!(sample(&renderer), expected.color_primary);
            if let Some(dir) = std::env::var_os("ZANT_COMPONENT_SNAPSHOT_DIR") {
                let path =
                    std::path::PathBuf::from(dir).join(format!("zant-apple-{name}{suffix}.png"));
                assert!(renderer.write_png(path.to_str().unwrap()));
            }

            let point = PointerEvent {
                x,
                y,
                ..Default::default()
            };
            runtime.dispatch(Event::PointerMove(point));
            frame(&mut runtime, &mut renderer);
            assert_eq!(sample(&renderer), expected.color_primary_hover);
            runtime.dispatch(Event::PointerDown(point));
            frame(&mut runtime, &mut renderer);
            assert!(
                runtime.tree.animating.is_empty(),
                "press snaps with motion off"
            );
            assert_eq!(sample(&renderer), expected.color_primary_active);
            runtime.dispatch(Event::PointerUp(point));
            frame(&mut runtime, &mut renderer);
            assert!(!button(&runtime, "btn-primary").focus_visible);
            runtime.dispatch(Event::KeyDown(KeyEvent {
                key: Key::Tab,
                modifiers: Default::default(),
                repeat: false,
            }));
            frame(&mut runtime, &mut renderer);
            assert!(button(&runtime, "btn-default").focus_visible);

            // Motion is disabled for this test binary. A captured drag must
            // paint its final value in the same frame and leave no timer.
            let id = runtime.find_key("slider").unwrap();
            let slider = runtime.tree.bounds(id);
            let point = PointerEvent {
                x: slider.x + slider.width * 0.5,
                y: slider.y + slider.height * 0.5,
                ..Default::default()
            };
            runtime.dispatch(Event::PointerDown(point));
            frame(&mut runtime, &mut renderer);
            assert_eq!(runtime.pointer_capture, Some(id));
            let outside = PointerEvent {
                x: slider.right() + 64.0,
                ..point
            };
            runtime.dispatch(Event::PointerMove(outside));
            runtime.dispatch(Event::PointerUp(outside));
            frame(&mut runtime, &mut renderer);
            assert_eq!(
                runtime.app_state_mut::<ComponentsApp>().last_event(),
                Some("slider 100")
            );
            assert_eq!(
                renderer.pixel_at((slider.right() - 32.0) as usize, point.y as usize),
                Some(expected.color_primary)
            );
            assert!(!runtime.any_animation);
            assert!(runtime.tree.animating.is_empty());
        }
    }
}
