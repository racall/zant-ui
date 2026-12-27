//! Drop pointer ownership before an id can be recycled or a view replaced.
use super::Runtime;
use crate::core::{events::PointerEvent, node::NodeId};

pub(crate) enum Cleanup {
    Node(NodeId),
    Blur,
    Remount,
}

impl Runtime {
    pub(crate) fn cleanup_pointer(&mut self, reason: Cleanup) {
        let matches = |owner: Option<NodeId>| match reason {
            Cleanup::Node(id) => owner == Some(id),
            _ => owner.is_some(),
        };
        let p = PointerEvent {
            x: self.last_click_x,
            y: self.last_click_y,
            ..Default::default()
        };
        let blur = matches!(reason, Cleanup::Blur);
        // Only blur can notify a still-mounted pointer area. Reconciliation
        // and teardown must never re-enter user code.
        if matches(self.pointer_capture) {
            self.pointer_pressed = false;
            if let Some(id) = self.pointer_capture.take()
                && !self.cancel_control_drag(id)
                && blur
            {
                self.send_pointer(id, crate::ui::PointerPhase::Up, p, 0.0, 0.0);
            }
        }
        if matches(self.pressed_button) || matches(self.pressed_toggle) {
            self.pointer_pressed = false;
            self.clear_pressed();
        }
        if matches(self.drag_input) {
            self.pointer_pressed = false;
            self.drag_input = None;
        }
        if matches(self.pressed_link) {
            self.pointer_pressed = false;
            self.pressed_link = None;
        }
        if matches(self.pointer_hover_area) {
            if blur {
                self.update_pointer_hover(None, p);
            } else {
                self.pointer_hover_area = None;
            }
        }
        if matches(self.hover_box) {
            self.set_hover_box(None);
        }
        if matches(self.hovered) {
            self.set_hover(None);
        }
        if matches(self.tooltip_target) {
            self.clear_tooltip();
        }

        if let Cleanup::Node(id) = reason {
            if self.sel_root == Some(id)
                || self.sel_anchor.is_some_and(|point| point.node == id)
                || self.sel_focus.is_some_and(|point| point.node == id)
                || (!self.sel_marked.is_empty() && self.tree.get(id).text_sel.is_some())
                || (self.sel_root.is_some() && self.sel_unit.iter().any(|point| point.node == id))
            {
                if self.sel_dragging {
                    self.pointer_pressed = false;
                }
                self.clear_text_selection();
            }
        } else {
            self.pointer_position = None;
            self.pointer_pressed = false;
            self.click_count = 0;
            self.sel_dragging = false;
            if !blur {
                self.clear_text_selection();
            }
        }
    }
}
