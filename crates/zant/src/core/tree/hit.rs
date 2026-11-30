//! Hit testing (innermost interactive
//! node, hover boxes and wheel targets).
#![forbid(unsafe_code)]

use crate::core::node::{NodeData, NodeId};
use crate::core::tree::Tree;

/// What a subtree under the point says about the hover look.
enum HoverHit {
    /// This container's look applies.
    Found(NodeId),
    /// An interactive node without a look: only its ancestors can have one.
    Blocked,
    /// Nothing here: look further down the paint order.
    Miss,
}

impl Tree {
    pub fn hit_test(&self, x: f32, y: f32) -> Option<NodeId> {
        self.hit_test_node(self.root, x, y)
    }

    fn hit_test_node(&self, id: NodeId, x: f32, y: f32) -> Option<NodeId> {
        let node = &self.nodes[id as usize];
        if !node.in_flow() {
            return None;
        }
        if !node.bounds.contains(x, y) {
            return None;
        }
        let mut i = node.children.len();
        while i > 0 {
            i -= 1;
            if let Some(hit) = self.hit_test_node(node.children[i], x, y) {
                return Some(hit);
            }
        }
        if node.is_interactive() || node.visual.block_pointer {
            return Some(id);
        }
        None
    }

    /// The container whose hover look applies at `(x, y)`: walking the
    /// tree top-down in paint order, the innermost one with a hover look
    /// whose subtree is under the point first; an interactive (or
    /// pointer-blocking) node there passes the look to its nearest ancestor
    /// with one. Plain content above an interactive node (a list's rows
    /// over the list's own pointer area) keeps its row's look.
    pub fn hover_box_at(&self, x: f32, y: f32) -> Option<NodeId> {
        match self.hover_box_node(self.root, x, y) {
            HoverHit::Found(id) => Some(id),
            HoverHit::Blocked | HoverHit::Miss => None,
        }
    }

    fn hover_box_node(&self, id: NodeId, x: f32, y: f32) -> HoverHit {
        let node = &self.nodes[id as usize];
        if !node.in_flow() || !node.bounds.contains(x, y) {
            return HoverHit::Miss;
        }
        let looks = matches!(&node.data, NodeData::Container(data) if data.hover_visual.is_some());
        let mut i = node.children.len();
        while i > 0 {
            i -= 1;
            match self.hover_box_node(node.children[i], x, y) {
                HoverHit::Miss => {}
                HoverHit::Found(hit) => return HoverHit::Found(hit),
                HoverHit::Blocked if looks => return HoverHit::Found(id),
                HoverHit::Blocked => return HoverHit::Blocked,
            }
        }
        if looks {
            HoverHit::Found(id)
        } else if node.is_interactive() || node.visual.block_pointer {
            HoverHit::Blocked
        } else {
            HoverHit::Miss
        }
    }

    /// Innermost node under `(x, y)` that takes wheel input: a scroll
    /// container with overflow or a pointer area with `capture_scroll`.
    pub fn wheel_target_at(&self, x: f32, y: f32) -> Option<NodeId> {
        self.wheel_target_node(self.root, x, y)
    }

    fn wheel_target_node(&self, id: NodeId, x: f32, y: f32) -> Option<NodeId> {
        let node = &self.nodes[id as usize];
        if !node.in_flow() || !node.bounds.contains(x, y) {
            return None;
        }
        let mut i = node.children.len();
        while i > 0 {
            i -= 1;
            if let Some(hit) = self.wheel_target_node(node.children[i], x, y) {
                return Some(hit);
            }
        }
        if let NodeData::Container(data) = &node.data {
            if data
                .pointer
                .as_ref()
                .is_some_and(|area| area.capture_scroll)
            {
                return Some(id);
            }
            if node.style.scroll && data.content_height > node.bounds.height + 0.5 {
                return Some(id);
            }
        }
        None
    }
}
