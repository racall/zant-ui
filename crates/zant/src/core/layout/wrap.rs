//! Wrapping row layout (`wrap`).
#![forbid(unsafe_code)]

use crate::core::layout::Nodes;
use crate::core::layout::container::layout_node;
use crate::core::layout::intrinsic::{
    clamp_dim, effective_align, gap_cross, gap_main, intrinsic_height, intrinsic_width,
    resolve_width,
};
use crate::core::node::NodeId;
use crate::flex;
use crate::theme::tokens::Theme;

struct WrapLine {
    start: usize,
    end: usize,
    free: f32,
    height: f32,
}

/// Lays out a wrapping row: rows wrap into lines, each justified on its own.
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_row_wrap(
    nodes: &mut Nodes<'_>,
    id: NodeId,
    ids: &[NodeId],
    inner_x: f32,
    inner_y: f32,
    inner_width: f32,
    inner_height: Option<f32>,
    theme: Theme,
) {
    let n = ids.len();
    let style = nodes[id].style;
    if n == 0 {
        if inner_height.is_none() {
            nodes[id].bounds.height = style.padding.vertical();
        }
        return;
    }
    let main_gap = gap_main(&style);
    let mut items = super::ScratchItems::take();
    items.reserve(n);
    let mut widths = super::ScratchFloats::take();
    widths.resize(n, 0.0);
    let mut heights = super::ScratchFloats::take();
    heights.resize(n, 0.0);

    for &child_id in ids {
        let child_style = super::intrinsic::main_style(&nodes[child_id], true);
        let mut base = child_style
            .basis
            .or_else(|| resolve_width(&child_style, inner_width))
            .unwrap_or_else(|| intrinsic_width(nodes, child_id, inner_width, theme));
        base = clamp_dim(&child_style, base, true);
        items.push(flex::Item {
            base,
            grow: child_style.grow,
            shrink: child_style.shrink,
            min: child_style.min_width.unwrap_or(0.0),
            max: child_style.max_width.unwrap_or(f32::INFINITY),
            margin_start: child_style.margin.left,
            margin_end: child_style.margin.right,
        });
    }

    let mut lines: Vec<WrapLine> = Vec::new();
    let mut start = 0usize;
    let mut used: f32 = 0.0;
    for (i, &child_id) in ids.iter().enumerate() {
        let child_style = nodes[child_id].style;
        let outer = items[i].base + child_style.margin.horizontal();
        if i > start && used + main_gap + outer > inner_width + 0.01 {
            lines.push(WrapLine {
                start,
                end: i,
                free: 0.0,
                height: 0.0,
            });
            start = i;
            used = outer;
        } else {
            if i > start {
                used += main_gap;
            }
            used += outer;
        }
    }
    lines.push(WrapLine {
        start,
        end: n,
        free: 0.0,
        height: 0.0,
    });

    // Resolve each line before measuring. A label after a small icon must
    // wrap at its own allocated width, including flex growth or shrinkage.
    let mut total = 0.0;
    for line in &mut lines {
        let range = line.start..line.end;
        line.free = flex::resolve(
            &items[range.clone()],
            inner_width,
            main_gap,
            &mut widths[range.clone()],
        )
        .max(0.0);
        for i in range {
            let child = ids[i];
            let child_style = nodes[child].style;
            heights[i] = super::intrinsic::resolve_height(&child_style, inner_height)
                .unwrap_or_else(|| intrinsic_height(nodes, child, widths[i], theme));
            line.height = line.height.max(heights[i] + child_style.margin.vertical());
        }
        if line.height <= 0.0 {
            line.height = 1.0;
        }
        if line.start > 0 {
            total += gap_cross(&style);
        }
        total += line.height;
    }
    let final_height = inner_height.unwrap_or(total);
    if inner_height.is_none() {
        nodes[id].bounds.height = clamp_dim(&style, style.padding.vertical() + total, false);
    }

    let free_cross = (final_height - total).max(0.0);
    let mut offset: f32 = 0.0;
    let mut between: f32 = 0.0;
    let line_count = lines.len();
    match style.align_content {
        flex::AlignContent::Start | flex::AlignContent::Stretch => {}
        flex::AlignContent::End => offset = free_cross,
        flex::AlignContent::Center => offset = free_cross * 0.5,
        flex::AlignContent::SpaceBetween => {
            if line_count > 1 {
                between = free_cross / (line_count - 1) as f32;
            }
        }
        flex::AlignContent::SpaceAround => {
            if line_count > 0 {
                offset = free_cross / (line_count * 2) as f32;
                between = free_cross / line_count as f32;
            }
        }
    }

    let mut line_y = inner_y + offset;
    for (index, line) in lines.iter().enumerate() {
        let line_height = line.height;
        let count = line.end - line.start;
        let distribution = flex::justify_distribution(style.justify, line.free, count);
        let mut cursor = inner_x + distribution.start_offset;
        for offset_in_line in 0..count {
            let i = line.start + offset_in_line;
            let child_id = ids[i];
            let child_style = nodes[child_id].style;
            let alignment = effective_align(&style, &child_style);
            let intrinsic_h = heights[i];
            let assigned_h =
                if let Some(h) = super::intrinsic::resolve_height(&child_style, inner_height) {
                    Some(h)
                } else if alignment == flex::Align::Stretch {
                    Some((line_height - child_style.margin.vertical()).max(0.0))
                } else {
                    None
                };
            let remaining = (line_height - child_style.margin.vertical() - intrinsic_h).max(0.0);
            let cross = match alignment {
                flex::Align::Start | flex::Align::Stretch => 0.0,
                flex::Align::Center => remaining * 0.5,
                flex::Align::End => remaining,
            };
            let _ = layout_node(
                nodes,
                child_id,
                cursor + child_style.margin.left,
                line_y + child_style.margin.top + cross,
                Some(widths[i]),
                assigned_h,
                widths[i],
                line_height,
                theme,
                false,
            );
            cursor += widths[i] + child_style.margin.right + main_gap + distribution.between;
        }
        line_y += line_height;
        if index + 1 < line_count {
            line_y += gap_cross(&style) + between;
        }
    }
}
