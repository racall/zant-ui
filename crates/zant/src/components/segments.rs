//! Geometry shared by segmented hit tracking and indicator paint.
//! Child zero is the indicator. Subsequent children are the measured items.
use crate::core::geometry::Rect;
use crate::core::node::{NodeId, RetainedNode};
use crate::core::tree::Tree;
use crate::renderer::canvas::{Canvas, Glass};

pub(crate) fn paint_lens(
    canvas: Canvas,
    rect: Rect,
    node: &RetainedNode,
    lift: f32,
    theme: crate::theme::Theme,
) -> bool {
    let Some(color) = node.visual.background else {
        return false;
    };
    if !node.enabled || lift <= 0.001 {
        return false;
    }
    let pad = 2.0 * lift;
    let lens = Rect::init(
        rect.x - pad,
        rect.y - pad,
        rect.width + pad * 2.0,
        rect.height + pad * 2.0,
    );
    canvas.lens(
        lens,
        node.visual.radius + pad,
        lift,
        Glass::Convex,
        color,
        crate::theme::tokens::is_dark(theme),
    )
}

pub fn center(rect: Rect) -> f32 {
    rect.x + rect.width * 0.5
}

pub fn interpolate(tree: &Tree, track: NodeId, index: f32) -> Option<Rect> {
    let (_, items) = tree.get(track).children.split_first()?;
    let last = items.len().checked_sub(1)?;
    let index = index.clamp(0.0, last as f32);
    let i = index as usize;
    let mut a = tree.bounds(items[i]);
    let b = tree.bounds(items[(i + 1).min(last)]);
    let t = index - i as f32;
    a.x += (b.x - a.x) * t;
    a.width += (b.width - a.width) * t;
    Some(a)
}

/// Fractional index and local pitch for converting release velocity.
pub fn position(tree: &Tree, track: NodeId, x: f32) -> (f64, f64) {
    let items = &tree.get(track).children[1..];
    for (i, pair) in items.windows(2).enumerate() {
        let a = center(tree.bounds(pair[0]));
        let b = center(tree.bounds(pair[1]));
        if x <= b || i + 2 == items.len() {
            let pitch = (b - a).max(1.0);
            return (
                i as f64 + f64::from(((x - a) / pitch).clamp(0.0, 1.0)),
                f64::from(pitch),
            );
        }
    }
    (0.0, 1.0)
}

// The option layout is private to Segmented. Only this module resolves
// hit buttons and the indicator; the runtime owns capture and callbacks.
use crate::core::events::PointerEvent;
use crate::core::node::NodeData;
use crate::ui::IndexAction;

fn hit_button(tree: &Tree, track: NodeId, index: usize) -> Option<NodeId> {
    let item = *tree.get(track).children.get(index.checked_add(1)?)?;
    tree.get(item).children.first().copied()
}

pub fn begin(tree: &mut Tree, hit: NodeId, x: f32, now: i64) -> Option<NodeId> {
    let node = tree.get(hit);
    let NodeData::Button(button) = &node.data else {
        return None;
    };
    let track = tree.get(node.parent?).parent?;
    let indicator = *tree.get(track).children.first()?;
    let index = button.index;
    if hit_button(tree, track, index)? != hit {
        return None;
    }
    let origin = center(node.bounds);
    let thumb = tree.get_mut(indicator).container_mut()?.segment.as_mut()?;
    thumb.begin(x, origin, now);
    thumb.follow(index as f64);
    Some(indicator)
}

/// Resolve the release against the current item boxes, which may have
/// changed during a drag. Return an owned action before app code runs.
pub fn drag(
    tree: &mut Tree,
    id: NodeId,
    p: PointerEvent,
    now: i64,
    up: bool,
) -> Option<(IndexAction, usize)> {
    let node = tree.get_mut(id);
    let track = node.parent?;
    let selected = usize::from(node.style.anchor.unwrap_or(0));
    let drag = node.container_mut()?.segment.as_mut()?.drag.as_mut()?;
    let x = drag.sample(p.x, now);
    let moved = drag.moved();
    let speed = if moved && up { drag.velocity(now) } else { 0.0 };
    let x = if up && moved { drag.projected(now) } else { x };
    let (position, pitch) = position(tree, track, x);
    let cancel = up && !moved && !tree.bounds(track).contains(p.x, p.y);
    let thumb = tree.get_mut(id).container_mut()?.segment.as_mut()?;
    if !up {
        if moved && thumb.follow(position) {
            tree.poke(id);
        }
        return None;
    }
    let index = if cancel {
        selected
    } else {
        position.round() as usize
    };
    let velocity = if moved {
        speed / pitch
    } else {
        thumb.position.spring.velocity()
    };
    thumb.snap_to(index as f64, velocity);
    tree.poke(id);
    if cancel || (moved && selected == index) {
        return None;
    }
    let hit = tree.get(hit_button(tree, track, index)?);
    let NodeData::Button(button) = &hit.data else {
        return None;
    };
    Some((button.index_action.clone()?, index))
}
