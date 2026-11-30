//! Options of the chart builders (`ui::line_chart`, `ui::gauge`).
#![forbid(unsafe_code)]

use crate::Str;

use super::super::element::Node;

/// `ui::line_chart`: a series as a smooth line over a fading area (ECharts'
/// line series with `smooth` and `areaStyle`), drawn by the renderer.
#[derive(Clone, zant_macros::TsxProps)]
pub struct LineChartOptions {
    pub key: Option<Str>,
    /// The series, oldest first.
    pub values: Vec<f64>,
    pub width: f32,
    pub height: f32,
    /// Points the width holds (0: as many as `values`). With fewer values
    /// the line starts at the right, like a history that is filling up.
    pub length: f32,
    /// The value at the bottom.
    pub min: f32,
    /// The value at the top (default: the largest value, at least `min + 1`).
    pub max: Option<f32>,
    /// Line color (default: the theme's primary color).
    pub color: Option<u32>,
    pub line_width: f32,
    /// Monotone cubic curve (no overshoot); false: straight segments.
    pub smooth: bool,
    /// The area under the line, fading toward the bottom.
    pub area: bool,
    /// Opacity of the area at the line (0–1).
    pub area_opacity: f32,
    /// A soft glow around the line (its radius in px, 0: none).
    pub glow: f32,
    /// Values grow downward from the top (a mirrored second series).
    pub invert: bool,
    /// A dot on the newest value.
    pub dot: bool,
    /// A soft glow around that dot only (its radius in px; 0: `glow`'s).
    pub dot_glow: f32,
    /// A dot grid behind the line: columns × rows cells (0: none).
    pub grid_columns: f32,
    pub grid_rows: f32,
    pub grid_color: Option<u32>,
}

impl Default for LineChartOptions {
    fn default() -> Self {
        LineChartOptions {
            key: None,
            values: Vec::new(),
            width: 160.0,
            height: 48.0,
            length: 0.0,
            min: 0.0,
            max: None,
            color: None,
            line_width: 1.5,
            smooth: true,
            area: true,
            area_opacity: 0.35,
            glow: 0.0,
            invert: false,
            dot: false,
            dot_glow: 0.0,
            grid_columns: 0.0,
            grid_rows: 0.0,
            grid_color: None,
        }
    }
}

/// `ui::gauge`: a ring or arc filled to `percent` (ECharts' gauge with
/// `startAngle` / sweep and split segments), its children centered inside.
#[derive(Clone, zant_macros::TsxProps)]
pub struct GaugeOptions {
    pub key: Option<Str>,
    /// 0–100.
    pub percent: f32,
    /// Width and height.
    pub size: f32,
    /// Width of the ring.
    pub thickness: f32,
    /// Fill color (default: the theme's primary color).
    pub color: Option<u32>,
    /// The unfilled part (default: the theme's secondary fill).
    pub track_color: Option<u32>,
    /// Where the arc starts, in degrees clockwise from 12 o'clock.
    pub start_angle: f32,
    /// How far the arc goes, in degrees (360: a full ring).
    pub sweep: f32,
    /// Split into this many segments with gaps (0: continuous).
    pub segments: f32,
    /// Gap between segments, in degrees.
    pub segment_gap: f32,
    /// A soft glow around the filled part (its radius in px, 0: none).
    pub glow: f32,
    pub children: Vec<Node>,
}

impl Default for GaugeOptions {
    fn default() -> Self {
        GaugeOptions {
            key: None,
            percent: 0.0,
            size: 64.0,
            thickness: 6.0,
            color: None,
            track_color: None,
            start_angle: 0.0,
            sweep: 360.0,
            segments: 0.0,
            segment_gap: 3.0,
            glow: 0.0,
            children: Vec::new(),
        }
    }
}
