//! Apple materials in logical points. The native bridge only scales and
//! evaluates these parameters. Resting controls never sample a backdrop.
use super::canvas::{Canvas, Glass};
use crate::core::geometry::Rect;
use crate::theme::tokens::{self, Theme, is_dark, with_alpha};
use zant_sys::skia::ZantGlassSpec;

pub const MENU: f32 = 14.;
pub const SHEET: f32 = 19.;
pub const DIALOG: f32 = 24.;
pub const PANEL: f32 = 36.;
pub const THUMB_RATIO: f32 = 1.4;

pub(crate) fn optics(profile: Glass, rect: Rect, dark: bool) -> ZantGlassSpec {
    let panel = profile == Glass::Frosted;
    let primary = if dark { 0.86 } else { 0.76 };
    ZantGlassSpec {
        blur: if panel { 14. } else { 0. },
        bevel: if panel {
            8.
        } else {
            0.17 * rect.height.min(rect.width)
        },
        stroke: if dark { 0.9 } else { 1. },
        strength: if panel { 0.92 } else { 1. },
        saturation: if dark { 1.18 } else { 1.12 },
        tint: match (panel, dark) {
            (true, true) => 0.26,
            (true, false) => 0.60,
            (false, true) => 0.08,
            (false, false) => 0.19,
        },
        primary,
        secondary: 0.30 * primary,
        lip: profile != Glass::Convex,
        dark,
    }
}

pub fn opacity(color: u32, enabled: bool) -> u32 {
    if enabled {
        color
    } else {
        with_alpha(
            color,
            (f32::from(tokens::alpha(color)) * 0.55).round() as u8,
        )
    }
}

pub fn outset(r: Rect, d: f32) -> Rect {
    Rect::init(r.x - d, r.y - d, r.width + 2. * d, r.height + 2. * d)
}

pub fn focus(c: Canvas, r: Rect, radius: f32, t: Theme) {
    c.stroke_round_rect(
        outset(r, 2.5),
        radius + 2.5,
        with_alpha(t.color_primary, 0xb8),
        3.,
    );
}

fn bounds(r: Rect) -> zant_sys::skia::ZantRect {
    zant_sys::skia::ZantRect {
        x: r.x,
        y: r.y,
        width: r.width,
        height: r.height,
    }
}

pub(crate) fn rim(c: Canvas, r: Rect, radius: f32, dark: bool, hover: f32) {
    let o = optics(Glass::Convex, r, dark);
    let gain = 0.18 + 0.64 * hover.clamp(0., 1.);
    // SAFETY: the canvas lives for the duration of this paint call.
    unsafe {
        zant_sys::skia::zant_canvas_rim(
            c.handle(),
            bounds(r),
            radius,
            o.stroke,
            o.primary * gain,
            o.secondary * gain,
        )
    }
}

/// Contact and ambient penumbrae. Thin controls use analytic outlines so
/// their shadows never need a mask texture.
pub fn elevation(c: Canvas, r: Rect, radius: f32, dark: bool, large: bool) {
    let alpha = if dark { 0x39000000 } else { 0x20000000 };
    if large {
        c.save();
        // SAFETY: the current frame owns the canvas. The clip is scoped below.
        unsafe { zant_sys::skia::zant_canvas_clip_out(c.handle(), bounds(r), radius) }
        for (dy, blur, color) in [(5., 10., alpha), (1., 2., alpha)] {
            c.shadow_round_rect(Rect { y: r.y + dy, ..r }, radius, color, blur);
        }
        c.restore();
    } else {
        for (dy, width, color) in [
            (1., 2., if dark { 0x16000000 } else { 0x09000000 }),
            (0.5, 1., alpha),
        ] {
            c.stroke_round_rect(Rect { y: r.y + dy, ..r }, radius, color, width);
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum Background {
    #[default]
    Solid,
    Panel,
    Chrome,
}

impl Background {
    pub(crate) fn paint(self, c: Canvas, r: Rect, radius: f32, color: u32, t: Theme) {
        let dark = is_dark(t);
        if self != Self::Solid {
            elevation(c, r, radius, dark, self == Self::Panel);
            if self == Self::Panel && c.lens(r, radius, 1., Glass::Frosted, color, dark) {
                return;
            }
        }
        if radius > 0. {
            c.fill_round_rect(r, radius, color);
        } else {
            c.fill_rect(r, color);
        }
        if self == Self::Chrome {
            c.stroke_round_rect(r, radius, t.color_border, 1.);
            rim(c, r, radius, dark, 0.);
        }
    }
}

pub fn selection(t: Theme) -> u32 {
    if is_dark(t) {
        0xff005ab9
    } else {
        t.color_primary
    }
}

/// A translucent resting surface with a bounded worst-case backdrop.
pub fn chrome(t: Theme) -> u32 {
    if is_dark(t) { 0xc1242426 } else { 0xb8ffffff }
}

#[cfg(test)]
mod captures;
#[cfg(test)]
mod states;
#[cfg(test)]
mod tests;
