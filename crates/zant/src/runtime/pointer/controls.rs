//! Native control capture uses the same lifetime as pointer areas. Only
//! committed selections and slider value changes call application code.
use super::Runtime;
use crate::components::{segments, toggle};
use crate::core::events::PointerEvent;
use crate::core::node::{NodeData, NodeId};

impl Runtime {
    pub(super) fn begin_control_drag(&mut self, id: NodeId, p: PointerEvent) -> bool {
        if let Some(previous) = self.pointer_capture
            && self.cancel_control_drag(previous)
        {
            self.pointer_capture = None;
        }
        let now = self.now_ms;
        let travel = toggle::drag::travel(self.tree.theme.apple_controls);
        let node = self.tree.get(id);
        let node_focusable = node.focusable;
        let capture = match &node.data {
            NodeData::Slider(_) => {
                self.focus_node(Some(id));
                self.pointer_capture = Some(id);
                let node = self.tree.get_mut(id);
                let NodeData::Slider(data) = &mut node.data else {
                    unreachable!()
                };
                let value = data.pointer(node.bounds, p.x, now, true, false);
                // A stationary grab still raises the lens without changing the value.
                self.tree.poke(id);
                self.change_slider(id, value);
                return true;
            }
            NodeData::Toggle(data) if data.thumb.is_some() => {
                self.focus_node(Some(id));
                let data = self.tree.get_mut(id).toggle_mut().unwrap();
                toggle::drag::begin(data, p.x, now, travel);
                id
            }
            NodeData::Button(_) => {
                let Some(indicator) = segments::begin(&mut self.tree, id, p.x, now) else {
                    return false;
                };
                if node_focusable {
                    self.focus_node(Some(id));
                }
                indicator
            }
            _ => return false,
        };
        self.pointer_capture = Some(capture);
        self.tree.poke(capture);
        true
    }

    pub(super) fn control_drag(&mut self, id: NodeId, p: PointerEvent, up: bool) -> bool {
        let now = self.now_ms;
        let travel = toggle::drag::travel(self.tree.theme.apple_controls);
        let node = self.tree.get_mut(id);
        match &mut node.data {
            NodeData::Slider(data) => {
                let value = data.pointer(node.bounds, p.x, now, false, up);
                if up {
                    self.tree.poke(id);
                }
                self.change_slider(id, value);
            }
            NodeData::Toggle(data) if data.thumb.is_some() => {
                if up {
                    let changed = toggle::drag::release(data, node.bounds, p, now, travel);
                    self.tree.poke(id);
                    if let Some(checked) = changed {
                        self.toggle_set(id, checked);
                    }
                } else if toggle::drag::follow(data, p.x, now, travel) {
                    self.tree.poke(id);
                }
            }
            NodeData::Container(data) if data.segment.is_some() => {
                if let Some((action, index)) = segments::drag(&mut self.tree, id, p, now, up) {
                    action.call(&mut super::action_cx(&mut self.app.borrow_mut()), index);
                }
            }
            _ => return false,
        }
        true
    }

    pub(crate) fn change_slider(&mut self, id: NodeId, value: f32) {
        let node = self.tree.get_mut(id);
        let NodeData::Slider(data) = &mut node.data else {
            return;
        };
        if !node.enabled || !data.change(value) {
            return;
        }
        let (action, value) = (data.on_change.clone(), data.range.value);
        self.tree.poke(id);
        if let Some(action) = action {
            self.needs_build = true;
            action.call(
                &mut super::action_cx(&mut self.app.borrow_mut()),
                f64::from(value),
            );
        }
    }

    pub(crate) fn cancel_control_drag(&mut self, id: NodeId) -> bool {
        let node = self.tree.get_mut(id);
        match &mut node.data {
            NodeData::Slider(data) => data.thumb.drag = None,
            NodeData::Toggle(data) => {
                let Some(thumb) = &mut data.thumb else {
                    return false;
                };
                data.pressed = false;
                thumb.release(f64::from(data.checked), 0.0);
            }
            NodeData::Container(data) => {
                let Some(thumb) = &mut data.segment else {
                    return false;
                };
                thumb.release(f64::from(node.style.anchor.unwrap_or(0)), 0.0);
            }
            _ => return false,
        }
        self.tree.poke(id);
        true
    }
}
