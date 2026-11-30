//! Container hover looks: which row lights up over a list's own pointer
//! area, under a pointer-blocking layer, and after the layout moves.

use super::Runtime;
use crate::core::events::{Event, Modifiers, PointerEvent};
use crate::core::node::{FlexStyle, NodeKind, PointerArea};
use crate::renderer::renderer::Renderer;
use crate::ui::RunOptions;
use crate::ui::actions::PointerAction;
use crate::ui::app::App;
use crate::ui::builders::{checkbox, column};
use crate::ui::element::{Element, Node};
use crate::ui::options::{BoxOptions, ToggleOptions};

fn pointer(x: f32, y: f32) -> PointerEvent {
    PointerEvent {
        x,
        y,
        button: crate::core::events::PointerButton::Left,
        modifiers: Modifiers::default(),
    }
}

fn frame(runtime: &mut Runtime, renderer: &mut Renderer) {
    let canvas = renderer.begin(1.0).expect("canvas");
    runtime.render_frame(canvas, 400.0, 300.0, 1.0);
    renderer.end();
}

/// A list's shape: its own pointer area (scrolling, selection) under the
/// rows, a row with a hover look over it, a button in the row, and a
/// pointer-blocking layer (a modal's backdrop) over part of everything.
struct Rows {
    modal: bool,
    /// where the row is (moved by a scroll / an insert above it)
    top: f32,
}

impl App for Rows {
    fn render(&mut self) -> Node {
        let area = Node::new(Element {
            kind: NodeKind::Container,
            layout: FlexStyle {
                absolute: true,
                top: Some(0.0),
                left: Some(0.0),
                width: Some(300.0),
                height: Some(200.0),
                ..Default::default()
            },
            pointer: Some(PointerArea {
                action: PointerAction::new(|_, _| false),
                capture_scroll: true,
                clicks: false,
            }),
            ..Element::default()
        });
        let button = checkbox(ToggleOptions {
            key: Some("row-button".into()),
            ..Default::default()
        });
        let row = column(BoxOptions {
            key: Some("row".into()),
            absolute: true,
            top: Some(self.top),
            left: Some(0.0),
            width: Some(300.0),
            height: Some(50.0),
            hover_background: Some(0xffcc_cccc),
            align_items: crate::flex::Align::End,
            children: crate::nodes![button],
            ..Default::default()
        });
        let mut children = crate::nodes![area, row];
        if self.modal {
            children.push(column(BoxOptions {
                absolute: true,
                top: Some(0.0),
                left: Some(0.0),
                width: Some(100.0),
                height: Some(200.0),
                block_pointer: true,
                ..Default::default()
            }));
        }
        column(BoxOptions {
            width: Some(300.0),
            height: Some(200.0),
            children,
            ..Default::default()
        })
    }
}

fn hover_box_named(runtime: &Runtime) -> Option<String> {
    let id = runtime.hover_box?;
    runtime.tree.get(id).key.as_ref().map(|k| k.to_string())
}

#[test]
fn a_row_shows_its_hover_look_over_the_list_area_under_it() {
    let mut runtime = Runtime::init(
        Rows {
            modal: false,
            top: 0.0,
        },
        RunOptions::default(),
    );
    let mut renderer = Renderer::create_raster(400, 300).expect("renderer");
    frame(&mut runtime, &mut renderer);
    // the row's plain part, over the list's pointer area
    runtime.dispatch(Event::PointerMove(pointer(40.0, 20.0)));
    assert_eq!(hover_box_named(&runtime).as_deref(), Some("row"));
    // the row's button: still the row's look
    let button = runtime
        .tree
        .nodes
        .iter()
        .find(|n| n.alive && n.key.as_deref() == Some("row-button"))
        .map(|n| n.bounds)
        .expect("the button");
    runtime.dispatch(Event::PointerMove(pointer(button.x + 2.0, button.y + 2.0)));
    assert_eq!(hover_box_named(&runtime).as_deref(), Some("row"));
    // below the row: only the list's area, no look
    runtime.dispatch(Event::PointerMove(pointer(40.0, 120.0)));
    assert_eq!(runtime.hover_box, None);
}

#[test]
fn a_pointer_blocking_layer_hides_the_hover_look_under_it() {
    let mut runtime = Runtime::init(
        Rows {
            modal: true,
            top: 0.0,
        },
        RunOptions::default(),
    );
    let mut renderer = Renderer::create_raster(400, 300).expect("renderer");
    frame(&mut runtime, &mut renderer);
    runtime.dispatch(Event::PointerMove(pointer(40.0, 20.0)));
    assert_eq!(runtime.hover_box, None, "the backdrop is over the row");
    runtime.dispatch(Event::PointerMove(pointer(150.0, 20.0)));
    assert_eq!(hover_box_named(&runtime).as_deref(), Some("row"));
}

#[test]
fn the_hover_look_follows_the_layout_under_a_resting_pointer() {
    let mut runtime = Runtime::init(
        Rows {
            modal: false,
            top: 0.0,
        },
        RunOptions::default(),
    );
    let mut renderer = Renderer::create_raster(400, 300).expect("renderer");
    frame(&mut runtime, &mut renderer);
    runtime.dispatch(Event::PointerMove(pointer(40.0, 20.0)));
    assert_eq!(hover_box_named(&runtime).as_deref(), Some("row"));
    // the row moves away (scrolled), the pointer stays: no look
    runtime.app_state_mut::<Rows>().top = 100.0;
    runtime.needs_build = true;
    frame(&mut runtime, &mut renderer);
    assert_eq!(runtime.hover_box, None);
    // and back under it: the look again, without a pointer move
    runtime.app_state_mut::<Rows>().top = 0.0;
    runtime.needs_build = true;
    frame(&mut runtime, &mut renderer);
    assert_eq!(hover_box_named(&runtime).as_deref(), Some("row"));
}
