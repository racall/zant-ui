//! `ui::gauge`: a ring or arc filled to a percent (drawn like the charts in
//! `charts.rs`).
#![forbid(unsafe_code)]

use crate::core::node::{FlexStyle, NodeKind};
use crate::core::vector::{Command, Point};
use crate::flex;

use super::super::context::current_theme;
use super::super::element::{Element, Node};
use super::super::options::GaugeOptions;
use super::charts::{boxed, fade, fill, vector_node};

/// A point at `radius` from `center`, `degrees` clockwise from 12 o'clock.
fn polar(center: f32, radius: f32, degrees: f32) -> Point {
    let angle = degrees.to_radians();
    [center + radius * angle.sin(), center - radius * angle.cos()]
}

/// The ring between `inner` and `outer` from `start` over `sweep` degrees.
fn sector(center: f32, inner: f32, outer: f32, start: f32, sweep: f32) -> Vec<Point> {
    let steps = ((sweep.abs() / 3.0).ceil() as usize).max(2);
    let mut points = Vec::with_capacity(steps * 2 + 2);
    for i in 0..=steps {
        points.push(polar(
            center,
            outer,
            start + sweep * i as f32 / steps as f32,
        ));
    }
    for i in (0..=steps).rev() {
        points.push(polar(
            center,
            inner.max(0.0),
            start + sweep * i as f32 / steps as f32,
        ));
    }
    points
}

/// The commands of a gauge in box coordinates.
pub(crate) fn gauge_commands(options: &GaugeOptions, color: u32, track: u32) -> Vec<Command> {
    let size = options.size.max(1.0);
    let center = size / 2.0;
    let glow = options.glow.max(0.0);
    let outer = (center - glow).max(1.0);
    let inner = (outer - options.thickness.max(0.5)).max(0.0);
    let sweep = options.sweep.clamp(0.0, 360.0);
    let start = options.start_angle;
    let percent = options.percent.clamp(0.0, 100.0);
    let mut commands = Vec::new();
    let mut lit: Vec<(f32, f32)> = Vec::new();
    let segments = options.segments.round().max(0.0) as usize;
    if segments > 0 {
        let full = sweep >= 359.99;
        let gaps = if full {
            segments
        } else {
            segments.saturating_sub(1)
        };
        let gap = options
            .segment_gap
            .max(0.0)
            .min(sweep / segments as f32 * 0.8);
        let each = (sweep - gap * gaps as f32) / segments as f32;
        // a segment lights once the value reaches its middle
        let on = ((percent / 100.0) * segments as f32).round() as usize;
        for i in 0..segments {
            let from = start + i as f32 * (each + gap);
            if i < on {
                lit.push((from, each));
            } else {
                commands.push(fill(sector(center, inner, outer, from, each), track));
            }
        }
    } else {
        if percent < 100.0 {
            let done = sweep * percent / 100.0;
            commands.push(fill(
                sector(center, inner, outer, start + done, sweep - done),
                track,
            ));
        }
        if percent > 0.0 {
            lit.push((start, sweep * percent / 100.0));
        }
    }
    for (from, span) in &lit {
        if glow > 0.0 {
            commands.push(fill(
                sector(center, inner - glow, outer + glow, *from, *span),
                fade(color, 0.08),
            ));
            commands.push(fill(
                sector(center, inner - glow / 2.0, outer + glow / 2.0, *from, *span),
                fade(color, 0.16),
            ));
        }
    }
    for (from, span) in lit {
        commands.push(fill(sector(center, inner, outer, from, span), color));
    }
    commands
}

/// `ui::gauge`: a ring or arc filled to `percent`, its children centered.
pub fn gauge(options: GaugeOptions) -> Node {
    let theme = current_theme();
    let color = options.color.unwrap_or(theme.color_primary);
    let track = options.track_color.unwrap_or(theme.color_fill_secondary);
    let size = options.size.max(1.0);
    let ring = vector_node(
        None,
        boxed(gauge_commands(&options, color, track), size, size),
        FlexStyle {
            width: Some(size),
            height: Some(size),
            absolute: true,
            top: Some(0.0),
            left: Some(0.0),
            ..FlexStyle::default()
        },
    );
    let mut children = Vec::with_capacity(options.children.len() + 1);
    children.push(ring);
    children.extend(options.children);
    Node::new(Element {
        kind: NodeKind::Container,
        key: options.key,
        layout: FlexStyle {
            direction: flex::Direction::Column,
            justify: flex::Justify::Center,
            align_items: flex::Align::Center,
            width: Some(size),
            height: Some(size),
            shrink: 0.0,
            ..FlexStyle::default()
        },
        children,
        ..Element::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_light_up_to_the_percent() {
        let options = GaugeOptions {
            percent: 50.0,
            segments: 10.0,
            ..Default::default()
        };
        let commands = gauge_commands(&options, 0xff00_ff00, 0xff11_1111);
        let lit = commands
            .iter()
            .filter(|c| matches!(c, Command::Path(p) if p.color == 0xff00_ff00))
            .count();
        assert_eq!(lit, 5);
        assert_eq!(commands.len(), 10);
    }

    #[test]
    fn a_continuous_gauge_is_track_then_fill() {
        let options = GaugeOptions {
            percent: 25.0,
            ..Default::default()
        };
        let commands = gauge_commands(&options, 0xff00_ff00, 0xff11_1111);
        assert_eq!(commands.len(), 2);
        let empty = gauge_commands(&GaugeOptions::default(), 0xff00_ff00, 0xff11_1111);
        assert_eq!(empty.len(), 1);
    }
}
