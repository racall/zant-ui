//! Surface decorators leave the layout, keys and event targets intact.
use crate::renderer::material::{self, Background};
use crate::ui::{Node, context::current_theme};
pub(crate) use material::focus;

/// Floating panel, with optical material while presented.
pub fn glass_panel(node: Node) -> Node {
    panel(node, material::PANEL, false)
}

/// Compact inline sheet, e.g. for a confirmation embedded in a window.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SheetState {
    Inline,
    Presented,
    Disabled,
}

pub fn sheet(node: Node, state: SheetState) -> Node {
    let mut sheet = panel(node, material::SHEET, state == SheetState::Disabled);
    sheet.make_mut().visual.focus_within = state != SheetState::Disabled;
    if state == SheetState::Inline {
        let v = &mut sheet.make_mut().visual;
        v.background = Some(material::chrome(current_theme()));
        v.brush = Background::Chrome;
    }
    sheet
}

pub(super) fn dialog(mut node: Node, disabled: bool) -> Node {
    if current_theme().apple_controls {
        return panel(node, material::DIALOG, disabled);
    }
    if disabled {
        disable(&mut node);
    }
    node
}

pub(super) fn panel(mut node: Node, radius: f32, disabled: bool) -> Node {
    let t = current_theme();
    let v = &mut node.make_mut().visual;
    v.radius = radius;
    v.shadow_color = None;
    v.background = Some(t.color_bg_elevated);
    v.brush = Background::Panel;
    if disabled {
        disable(&mut node);
    }
    node
}

fn disable(node: &mut Node) {
    let e = node.make_mut();
    e.enabled = false;
    e.focusable = false;
    e.visual.brush = Background::Solid;
    e.visual.shadow_color = None;
    e.visual.background = e
        .visual
        .background
        .map(|color| material::opacity(color, false));
    e.text_style.color = material::opacity(e.text_style.color, false);
    for child in &mut e.children {
        disable(child);
    }
}
