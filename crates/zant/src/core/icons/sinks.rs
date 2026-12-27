//! Sinks that turn traced icons into canvas paths or drawings.

use super::*;

/// Stroke width in icon units for a given pixel size (≈1.5px at 16px).
pub fn default_stroke(size: f32) -> f32 {
    (size / 24.0 * 2.0).max(1.2)
}

// ── immediate painting (buttons) ──────────────────────────────────────────

/// [`Sink`] that strokes directly on a [`Canvas`].
pub(super) struct CanvasSink {
    canvas: Canvas,
    points: Vec<Point>,
    contours: Vec<i32>,
    /// Top-left of the icon box, in canvas space.
    x: f32,
    y: f32,
    scale: f32,
    color: u32,
    width: f32,
}

impl Sink for CanvasSink {
    fn stroke(&mut self, points: &[Point], closed: bool) {
        let Ok(len) = i32::try_from(points.len()) else {
            return;
        };
        if len < 2 {
            return;
        }
        self.contours.push(if closed { -len } else { len });
        self.points.extend(
            points
                .iter()
                .map(|p| [self.x + p[0] * self.scale, self.y + p[1] * self.scale]),
        );
    }

    fn dot(&mut self, x: f32, y: f32, r: f32) {
        let rr = r * self.scale + self.width * 0.25;
        let rect = Rect::init(
            self.x + x * self.scale - rr,
            self.y + y * self.scale - rr,
            rr * 2.0,
            rr * 2.0,
        );
        self.canvas.fill_round_rect(rect, rr, self.color);
    }
}

/// Paints `icon` centred at (cx, cy) with a `size`-px box.
pub fn paint(
    canvas: Canvas,
    icon: Icon,
    cx: f32,
    cy: f32,
    size: f32,
    color: u32,
    stroke: Option<f32>,
) {
    let width = stroke.unwrap_or_else(|| default_stroke(size));
    // Stroke all contours in one draw. Intersections receive the alpha
    // just once, without allocating a compositing layer for each icon.
    let mut sink = CanvasSink {
        points: Vec::new(),
        contours: Vec::new(),
        canvas,
        x: cx - size / 2.0,
        y: cy - size / 2.0,
        scale: size / 24.0,
        color,
        width,
    };
    trace(icon, &mut sink);
    canvas.stroke_contours(&sink.points, &sink.contours, color, width);
}

// ── retained drawings (ui.icon) ───────────────────────────────────────────

/// [`Sink`] that collects [`vector::Command`]s.
pub(super) struct BuildSink {
    commands: Vec<Command>,
    scale: f32,
    top: f32,
    color: u32,
    width: f32,
}

impl Sink for BuildSink {
    fn stroke(&mut self, points: &[Point], closed: bool) {
        let translated: Vec<Point> = points
            .iter()
            .map(|point| [point[0] * self.scale, point[1] * self.scale - self.top])
            .collect();
        self.commands.push(Command::Path(Path {
            points: translated,
            color: self.color,
            stroke_width: self.width,
            closed,
        }));
    }

    fn dot(&mut self, x: f32, y: f32, r: f32) {
        let rr = r * self.scale + self.width * 0.25;
        self.commands.push(Command::Rect(DrawingRect {
            x: x * self.scale - rr,
            y: y * self.scale - self.top - rr,
            width: rr * 2.0,
            height: rr * 2.0,
            radius: rr,
            color: self.color,
        }));
    }
}

/// A `size`×`size` drawing whose box sits entirely above the baseline.
pub fn drawing(icon: Icon, size: f32, color: u32, stroke: Option<f32>) -> Drawing {
    let width = stroke.unwrap_or_else(|| default_stroke(size));
    let mut sink = BuildSink {
        commands: Vec::new(),
        scale: size / 24.0,
        top: size,
        color,
        width,
    };
    trace(icon, &mut sink);
    let BuildSink { commands, .. } = sink;

    // Wyhash (seed 0x69636f6e) over the discriminant as a `u32`
    // (`#[repr(u32)]`), `size`, `color` and the stroke width. This is an
    // internal cache key, so only stability matters.
    let mut hasher = Wyhash::init(0x6963_6f6e);
    hasher.update(&(icon as u32).to_le_bytes());
    hasher.update(&size.to_le_bytes());
    hasher.update(&color.to_le_bytes());
    hasher.update(&width.to_le_bytes());
    Drawing {
        width: size,
        ascent: size,
        descent: 0.0,
        commands,
        hash: hasher.finish(),
    }
}
