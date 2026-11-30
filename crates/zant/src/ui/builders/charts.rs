//! Chart builders: `line_chart` (a smooth line over a fading area) here,
//! `gauge` (a ring or arc) in `gauge.rs`. Both are vector drawings the
//! renderer paints with Skia, the same on every platform.
#![forbid(unsafe_code)]

use std::rc::Rc;

use crate::Str;
use crate::core::node::{FlexStyle, NodeKind};
use crate::core::vector::{Command, Drawing, Path, Point, Rect};

use super::super::context::current_theme;
use super::super::element::{Element, Node};
use super::super::options::LineChartOptions;

/// `color` with its alpha scaled by `factor`.
pub(super) fn fade(color: u32, factor: f32) -> u32 {
    let alpha = ((color >> 24) as f32 * factor.clamp(0.0, 1.0)).round() as u32;
    (alpha << 24) | (color & 0x00ff_ffff)
}

pub(super) fn fill(points: Vec<Point>, color: u32) -> Command {
    Command::Path(Path {
        points,
        color,
        stroke_width: 0.0,
        closed: true,
    })
}

fn stroke(points: Vec<Point>, color: u32, width: f32) -> Command {
    Command::Path(Path {
        points,
        color,
        stroke_width: width,
        closed: false,
    })
}

fn dot(x: f32, y: f32, radius: f32, color: u32) -> Command {
    Command::Rect(Rect {
        x: x - radius,
        y: y - radius,
        width: radius * 2.0,
        height: radius * 2.0,
        color,
        radius,
    })
}

/// A drawing laid out from the top-left corner (`commands` in y-down box
/// coordinates), moved to the baseline origin vector drawings use.
pub(super) fn boxed(mut commands: Vec<Command>, width: f32, height: f32) -> Drawing {
    for command in &mut commands {
        match command {
            Command::Rect(rect) => rect.y -= height,
            Command::Path(path) => path.points.iter_mut().for_each(|point| point[1] -= height),
            Command::Line(line) => {
                line.y0 -= height;
                line.y1 -= height;
            }
            Command::Text(text) => text.y -= height,
        }
    }
    Drawing {
        width,
        ascent: height,
        descent: 0.0,
        commands,
        hash: 0,
    }
}

pub(super) fn vector_node(key: Option<Str>, drawing: Drawing, layout: FlexStyle) -> Node {
    Node::new(Element {
        kind: NodeKind::Vector,
        key,
        drawing: Some(Rc::new(drawing)),
        layout: FlexStyle {
            shrink: 0.0,
            ..layout
        },
        ..Element::default()
    })
}

/// Monotone cubic interpolation (Fritsch–Carlson) through `points` (x
/// increasing), `steps` points per segment: smooth, and never above or below
/// the values it passes through.
pub(crate) fn monotone(points: &[Point], steps: usize) -> Vec<Point> {
    let n = points.len();
    if n < 3 || steps < 2 {
        return points.to_vec();
    }
    let mut secant = vec![0.0f32; n - 1];
    for i in 0..n - 1 {
        let dx = points[i + 1][0] - points[i][0];
        secant[i] = if dx.abs() < 1e-6 {
            0.0
        } else {
            (points[i + 1][1] - points[i][1]) / dx
        };
    }
    let mut tangent = vec![0.0f32; n];
    tangent[0] = secant[0];
    tangent[n - 1] = secant[n - 2];
    for i in 1..n - 1 {
        tangent[i] = if secant[i - 1] * secant[i] <= 0.0 {
            0.0
        } else {
            (secant[i - 1] + secant[i]) / 2.0
        };
    }
    for i in 0..n - 1 {
        if secant[i] == 0.0 {
            tangent[i] = 0.0;
            tangent[i + 1] = 0.0;
            continue;
        }
        let a = tangent[i] / secant[i];
        let b = tangent[i + 1] / secant[i];
        let length = a * a + b * b;
        if length > 9.0 {
            let t = 3.0 / length.sqrt();
            tangent[i] = t * a * secant[i];
            tangent[i + 1] = t * b * secant[i];
        }
    }
    let mut out = Vec::with_capacity((n - 1) * steps + 1);
    for i in 0..n - 1 {
        let (p0, p1) = (points[i], points[i + 1]);
        let h = p1[0] - p0[0];
        for k in 0..steps {
            let t = k as f32 / steps as f32;
            let (t2, t3) = (t * t, t * t * t);
            let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
            let h10 = t3 - 2.0 * t2 + t;
            let h01 = -2.0 * t3 + 3.0 * t2;
            let h11 = t3 - t2;
            let y = h00 * p0[1] + h10 * h * tangent[i] + h01 * p1[1] + h11 * h * tangent[i + 1];
            out.push([p0[0] + h * t, y]);
        }
    }
    out.push(points[n - 1]);
    out
}

/// The commands of a line chart in box coordinates.
pub(crate) fn line_commands(options: &LineChartOptions, color: u32, grid: u32) -> Vec<Command> {
    let width = options.width.max(1.0);
    let height = options.height.max(1.0);
    let mut commands = Vec::new();
    let columns = options.grid_columns.round().max(0.0) as usize;
    let rows = options.grid_rows.round().max(0.0) as usize;
    if columns > 0 && rows > 0 {
        let grid = options.grid_color.unwrap_or(grid);
        for row in 0..=rows {
            for column in 0..=columns {
                let x = (width * column as f32 / columns as f32).clamp(0.75, width - 0.75);
                let y = (height * row as f32 / rows as f32).clamp(0.75, height - 0.75);
                commands.push(dot(x, y, 0.75, grid));
            }
        }
    }
    let values = &options.values;
    let n = values.len();
    if n == 0 {
        return commands;
    }
    let line = options.line_width.max(0.5);
    let marker = if options.dot { line + 1.5 } else { 0.0 };
    // the dot's halo
    let halo = match (options.dot, options.dot_glow > 0.0) {
        (false, _) => 0.0,
        (true, true) => options.dot_glow,
        (true, false) => options.glow,
    };
    let min = options.min;
    let max = options
        .max
        .unwrap_or_else(|| values.iter().fold(min + 1.0, |m, v| m.max(*v as f32)))
        .max(min + f32::EPSILON);
    // the line stays inside the box: half its width (or the dot) from the edges
    let pad = (line / 2.0).max(marker);
    // the newest point (and its halo) stays inside the right edge
    let right = width - (marker + halo).max(line / 2.0);
    let usable = (height - pad - line / 2.0).max(1.0);
    let slots = (options.length.round().max(0.0) as usize).max(n);
    let step = if slots > 1 {
        right / (slots - 1) as f32
    } else {
        0.0
    };
    let base = if options.invert { 0.0 } else { height };
    let points: Vec<Point> = values
        .iter()
        .enumerate()
        .map(|(i, value)| {
            let f = ((*value as f32 - min) / (max - min)).clamp(0.0, 1.0);
            let x = right - (n - 1 - i) as f32 * step;
            let y = if options.invert {
                line / 2.0 + f * usable
            } else {
                height - line / 2.0 - f * usable
            };
            [x, y]
        })
        .collect();
    let curve = if options.smooth {
        // ~3 px per interpolated step
        let steps = ((step / 3.0).round() as usize).clamp(2, 10);
        monotone(&points, steps)
    } else {
        points.clone()
    };
    if options.area && curve.len() > 1 {
        // ~3 px bands following the line, each fainter: reads as a smooth
        // gradient toward the base (at most 24 paths)
        let bands = ((height / 3.0).ceil() as usize).clamp(4, 24);
        let toward = if options.invert { -1.0 } else { 1.0 };
        let shifted = |offset: f32| -> Vec<Point> {
            curve
                .iter()
                .map(|p| {
                    let y = p[1] + toward * offset;
                    [
                        p[0],
                        if options.invert {
                            y.max(base)
                        } else {
                            y.min(base)
                        },
                    ]
                })
                .collect()
        };
        for band in 0..bands {
            let near = shifted(height * band as f32 / bands as f32);
            let far = shifted(height * (band + 1) as f32 / bands as f32);
            let strength = 1.0 - (band as f32 + 0.5) / bands as f32;
            let mut polygon = near;
            polygon.extend(far.into_iter().rev());
            commands.push(fill(
                polygon,
                fade(color, options.area_opacity * strength * strength),
            ));
        }
    }
    if curve.len() > 1 {
        if options.glow > 0.0 {
            commands.push(stroke(
                curve.clone(),
                fade(color, 0.10),
                line + options.glow * 2.0,
            ));
            commands.push(stroke(
                curve.clone(),
                fade(color, 0.22),
                line + options.glow,
            ));
        }
        commands.push(stroke(curve, color, line));
    }
    if options.dot {
        let [x, y] = points[n - 1];
        if halo > 0.0 {
            commands.push(dot(x, y, marker + halo, fade(color, 0.2)));
        }
        commands.push(dot(x, y, marker, color));
    }
    commands
}

/// `ui::line_chart`: `values` as a smooth line over a fading area.
pub fn line_chart(options: LineChartOptions) -> Node {
    let theme = current_theme();
    let color = options.color.unwrap_or(theme.color_primary);
    let width = options.width.max(1.0);
    let height = options.height.max(1.0);
    let commands = line_commands(&options, color, theme.color_border);
    vector_node(
        options.key,
        boxed(commands, width, height),
        FlexStyle {
            width: Some(width),
            height: Some(height),
            ..FlexStyle::default()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_monotone_curve_stays_between_its_points() {
        let points = [
            [0.0, 10.0],
            [10.0, 0.0],
            [20.0, 0.0],
            [30.0, 10.0],
            [40.0, 10.0],
        ];
        let curve = monotone(&points, 8);
        assert_eq!(curve.first(), Some(&points[0]));
        assert_eq!(curve.last(), Some(&points[4]));
        for point in &curve {
            assert!((0.0..=10.0).contains(&point[1]), "{point:?} overshoots");
        }
        for pair in curve.windows(2) {
            assert!(pair[1][0] >= pair[0][0]);
        }
    }

    #[test]
    fn a_short_history_starts_at_the_right() {
        let options = LineChartOptions {
            values: vec![0.0, 10.0],
            width: 100.0,
            height: 20.0,
            length: 11.0,
            smooth: false,
            area: false,
            max: Some(10.0),
            ..Default::default()
        };
        let commands = line_commands(&options, 0xff00_ffff, 0);
        let Some(Command::Path(path)) = commands.last() else {
            panic!("no line");
        };
        let right = 100.0 - 0.75;
        assert_eq!(path.points.len(), 2);
        assert!((path.points[1][0] - right).abs() < 1e-3);
        assert!((path.points[0][0] - (right - right / 10.0)).abs() < 1e-3);
        // 0 at the bottom, the maximum at the top (inside half the line width)
        assert!((path.points[0][1] - 19.25).abs() < 1e-3);
        assert!((path.points[1][1] - 0.75).abs() < 1e-3);
    }

    #[test]
    fn the_dot_halo_stays_inside_the_right_edge() {
        let options = LineChartOptions {
            values: vec![0.0, 5.0],
            width: 100.0,
            height: 20.0,
            smooth: false,
            area: false,
            dot: true,
            dot_glow: 3.0,
            max: Some(10.0),
            ..Default::default()
        };
        let commands = line_commands(&options, 0xff00_ffff, 0);
        let halo = commands
            .iter()
            .find_map(|c| match c {
                Command::Rect(r) if r.color >> 24 < 0xff => Some(*r),
                _ => None,
            })
            .expect("halo");
        assert!(halo.x + halo.width <= 100.0 + 1e-3, "{halo:?}");
        // the line itself has no glow
        let strokes = commands
            .iter()
            .filter(|c| matches!(c, Command::Path(p) if p.stroke_width > 0.0))
            .count();
        assert_eq!(strokes, 1);
    }

    #[test]
    fn an_inverted_chart_hangs_from_the_top() {
        let options = LineChartOptions {
            values: vec![0.0, 0.0],
            height: 20.0,
            smooth: false,
            area: false,
            ..Default::default()
        };
        let down = line_commands(
            &LineChartOptions {
                invert: true,
                ..options.clone()
            },
            0xff00_ffff,
            0,
        );
        let Some(Command::Path(path)) = down.last() else {
            panic!("no line");
        };
        assert!(path.points.iter().all(|p| p[1] < 1.0));
    }
}
