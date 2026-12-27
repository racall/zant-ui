//! The antd button: paint and measure.
//!
//! Measures and paints the label (optionally with a leading icon), the antd
//! variant fills and borders, the keyboard focus ring and the click wave. The
//! transition values (`hover_t`, `press_t`, `wave_t`) are animated by the
//! runtime through [`animate`]; painting never starts a transition.
//! The palette lives in [`colors`], the `loading` spinner in [`spinner`].
#![forbid(unsafe_code)]

pub mod colors;
pub mod spinner;

use crate::core::geometry::Rect;
use crate::core::icons;
use crate::core::icons::Icon;
use crate::core::node::{ButtonData, ButtonSize, ButtonType, FlexStyle, NodeData, RetainedNode};
use crate::motion::easing;
use crate::motion::motion;
use crate::renderer::text;
use crate::renderer::{canvas::Canvas, material};
use crate::theme::tokens;
use crate::theme::tokens::Theme;

pub const HORIZONTAL_PADDING_MIDDLE: f32 = 15.0;
pub const HORIZONTAL_PADDING_SMALL: f32 = 7.0;
pub const HORIZONTAL_PADDING_LARGE: f32 = 15.0;

const ICON_GAP: f32 = 8.0;

/// antd `opacityLoading`.
const LOADING_OPACITY: f32 = 0.65;

pub fn control_height(size: ButtonSize) -> f32 {
    match size {
        ButtonSize::Small => 24.0,
        ButtonSize::Middle => 32.0,
        ButtonSize::Large => 40.0,
    }
}

pub fn horizontal_padding(size: ButtonSize, button_type: ButtonType) -> f32 {
    if button_type == ButtonType::Text {
        return match size {
            ButtonSize::Small => 8.0,
            ButtonSize::Middle => 10.0,
            ButtonSize::Large => 12.0,
        };
    }
    if button_type == ButtonType::Link
        || button_type == ButtonType::Plain
        || is_caption(button_type)
    {
        return 0.0;
    }
    match size {
        ButtonSize::Small => HORIZONTAL_PADDING_SMALL,
        ButtonSize::Middle => HORIZONTAL_PADDING_MIDDLE,
        ButtonSize::Large => HORIZONTAL_PADDING_LARGE,
    }
}

pub fn font_size(size: ButtonSize) -> f32 {
    match size {
        ButtonSize::Small => 12.0,
        ButtonSize::Middle => 14.0,
        ButtonSize::Large => 16.0,
    }
}

fn is_caption(button_type: ButtonType) -> bool {
    button_type == ButtonType::Caption || button_type == ButtonType::CaptionClose
}

pub fn measure_width(
    data: &mut ButtonData,
    style: &FlexStyle,
    enabled: bool,
    theme: Theme,
    max_width: f32,
) -> f32 {
    let _ = max_width;
    if let Some(width) = style.width {
        return width;
    }
    // same colour as paint, so measuring does not re-shape the label
    let color = match data.text_color {
        Some(custom) if enabled => custom,
        _ => colors::text_color(data, enabled, theme),
    };
    // antd `icon-only`: a square button (an empty label measures nothing)
    if data.label.is_empty()
        && (data.icon != Icon::None || data.loading)
        && !is_caption(data.button_type)
        && data.button_type != ButtonType::Plain
    {
        return control_height(data.size).min(style.max_width.unwrap_or(f32::INFINITY));
    }
    // antd: an icon (or the loading spinner) before the label, 8px apart
    let icon = if has_icon_and_label(data) {
        label_icon_size(data) + ICON_GAP
    } else {
        0.0
    };
    let padding = if data.button_type == ButtonType::Text {
        if data.label.is_empty() {
            0.0
        } else {
            label_padding(data)
        }
    } else {
        horizontal_padding(data.size, data.button_type)
    };
    let Some(layout) = data.ensure_layout(color) else {
        return control_height(data.size) * 2.0;
    };
    (icon + layout.metrics().longest_line + padding * 2.0)
        .min(style.max_width.unwrap_or(f32::INFINITY))
}

pub fn measure_height(style: &FlexStyle, data: &ButtonData) -> f32 {
    if let Some(height) = style.height {
        return height;
    }
    control_height(data.size)
}

pub fn paint(node: &mut RetainedNode, canvas: Canvas, theme: Theme) {
    if !node.visible {
        return;
    }
    let enabled = node.enabled;
    let bounds = node.bounds;
    let mut visual = node.visual;
    if visual.capsule {
        visual.radius = bounds.height.min(bounds.width) * 0.5;
    }
    let data = match &mut node.data {
        NodeData::Button(data) => data,
        _ => return,
    };
    // an empty plain button (hit area, dismiss layer) paints only an
    // explicit background
    if data.button_type == ButtonType::Plain && data.icon == Icon::None && data.label.is_empty() {
        if let Some(bg) = visual.background
            && tokens::alpha(bg) > 0
        {
            canvas.fill_round_rect(bounds, visual.radius, bg);
        }
        if enabled && data.focus_visible {
            material::focus(canvas, bounds, visual.radius, theme);
        }
        return;
    }
    let scale = 1.0 - 0.02 * data.scale.spring.value() as f32;
    if scale != 1.0 {
        let x = bounds.x + bounds.width * 0.5;
        let y = bounds.y + bounds.height * 0.5;
        canvas.save();
        canvas.translate(x, y);
        canvas.scale(scale, scale);
        canvas.translate(-x, -y);
    }
    let colors = colors::colors(data, enabled, theme);
    let interactive = enabled && !data.loading;
    let hover_t = if interactive { data.hover_t } else { 0.0 };
    let press_t = if interactive { data.press_t } else { 0.0 };
    let (animated_bg, animated_border, animated_text) = colors.at(hover_t, press_t);
    let bg = visual.background.unwrap_or(animated_bg);
    let border = visual.border_color.unwrap_or(animated_border);
    let rect = bounds;
    // antd `.ant-btn-loading`: the whole button at 65 % opacity
    if data.loading {
        canvas.save_layer_alpha(
            Rect::init(
                rect.x - 8.0,
                rect.y - 8.0,
                rect.width + 16.0,
                rect.height + 16.0,
            ),
            LOADING_OPACITY,
        );
    }

    if enabled && theme.apple_controls && data.button_type == ButtonType::Default {
        material::elevation(canvas, rect, visual.radius, tokens::is_dark(theme), false);
    }
    if tokens::alpha(bg) > 0 {
        canvas.fill_round_rect(rect, visual.radius, bg);
    }
    if data.button_type == ButtonType::Default && tokens::alpha(border) > 0 {
        canvas.stroke_round_rect(
            Rect::init(
                rect.x + 0.5,
                rect.y + 0.5,
                (rect.width - 1.0).max(0.0),
                (rect.height - 1.0).max(0.0),
            ),
            visual.radius,
            border,
            1.0,
        );
    }

    if enabled
        && theme.apple_controls
        && (data.button_type == ButtonType::Default
            || (hover_t > 0. && data.button_type == ButtonType::Text))
    {
        material::rim(
            canvas,
            rect,
            visual.radius,
            tokens::is_dark(theme),
            hover_t * (1. - press_t),
        );
    }
    // disabled buttons always use the disabled text colour (antd)
    let mut color = match data.text_color {
        Some(custom) if enabled => custom,
        _ => animated_text,
    };
    // borderless icon buttons: hover / press recolour the glyph instead
    if enabled && let Some(hover) = data.hover_text_color {
        color = tokens::lerp(color, hover, hover_t.max(press_t));
    }
    // the close glyph turns white on its red fill
    if data.button_type == ButtonType::CaptionClose {
        color = tokens::lerp(color, 0xffff_ffff, hover_t.max(press_t));
    }
    if has_icon_and_label(data) {
        paint_icon_label(data, bounds, canvas, color);
    } else if data.icon != Icon::None || spinner_only(data) {
        paint_icon(data, bounds, canvas, color);
    } else if !data.label.is_empty() {
        let padding = label_padding(data);
        let align = data.text_align;
        if let Some(layout) = data.ensure_layout(color) {
            let x = match align {
                text::Align::Left => rect.x + padding,
                text::Align::Right => rect.right() - layout.metrics().longest_line - padding,
                text::Align::Center => rect.x + (rect.width - layout.metrics().longest_line) * 0.5,
            };
            let y = rect.y + (rect.height - layout.metrics().height) * 0.5;
            layout.paint_label(canvas, x, y);
        }
    }

    if data.focus_visible && enabled && theme.apple_controls {
        if data.label.is_empty() && data.icon == Icon::None {
            canvas.stroke_round_rect(
                material::outset(rect, -1.),
                (visual.radius - 1.).max(0.),
                theme.color_text_secondary,
                1.,
            );
        } else {
            material::focus(canvas, rect, visual.radius, theme);
        }
    } else if data.focus_visible && enabled {
        let ring = Rect::init(
            rect.x - 2.0,
            rect.y - 2.0,
            rect.width + 4.0,
            rect.height + 4.0,
        );
        canvas.stroke_round_rect(
            ring,
            visual.radius + 2.0,
            tokens::with_alpha(theme.color_primary, 0x66),
            2.0,
        );
    }
    if !theme.apple_controls && data.wave_t < 1.0 {
        paint_wave(data, bounds, visual.radius, canvas, theme);
    }
    if data.loading {
        canvas.restore();
    }
    if scale != 1.0 {
        canvas.restore();
    }
}

/// antd click wave: a primary-coloured ring spreading 6px and fading out.
fn paint_wave(data: &ButtonData, bounds: Rect, radius: f32, canvas: Canvas, theme: Theme) {
    let ms = data.wave_t * 600.0;
    let spread = 6.0 * easing::apply(easing::Easing::EaseOutCirc, (ms / 400.0).min(1.0));
    let fade = 0.2 * (1.0 - easing::apply(easing::Easing::EaseOutCirc, ms / 600.0));
    if spread < 0.1 || fade < 0.004 {
        return;
    }
    let r = bounds;
    let half = spread * 0.5;
    // antd: the wave takes the button's colour
    let base = if data.danger {
        theme.color_error
    } else {
        theme.color_primary
    };
    let color = tokens::with_alpha(base, (255.0 * fade) as u8);
    canvas.stroke_round_rect(
        Rect::init(r.x - half, r.y - half, r.width + spread, r.height + spread),
        radius + half,
        color,
        spread,
    );
}

/// Apple tint transitions decelerate alongside the press spring.
/// Ant keeps its timed hover, press and click wave.
pub fn animate(data: &mut ButtonData, now: i64, theme: Theme) -> bool {
    let mid = motion::Transition {
        duration_ms: theme.motion_duration_mid as u16,
        easing: super::interaction::control_curve(theme),
        delay_ms: 0,
    };
    let fast = motion::Transition {
        duration_ms: theme.motion_duration_fast as u16,
        easing: super::interaction::control_curve(theme),
        delay_ms: 0,
    };
    data.hover
        .retarget(if data.hovered { 1.0 } else { 0.0 }, now, mid);
    data.press
        .retarget(if data.pressed { 1.0 } else { 0.0 }, now, fast);
    data.hover_t = data.hover.value(now);
    data.press_t = data.press.value(now);
    data.wave_t = data.wave.value(now);
    // the loading spinner turns for as long as the button loads (and stays
    // still with motion off)
    data.spin_t = spinner::turn(now);
    let spinning = data.loading && motion::enabled();
    let tactile = data.pressed
        && !data.loading
        && !is_caption(data.button_type)
        && (!data.label.is_empty()
            || data.icon != Icon::None
            || data.button_type != ButtonType::Plain);
    data.scale.tick(f64::from(tactile), now)
        || spinning
        || !(data.hover.done(now)
            && data.press.done(now)
            && (theme.apple_controls || data.wave.done(now)))
}

/// Starts the click wave (primary / default buttons only, not while
/// loading).
pub fn start_wave(data: &mut ButtonData, now: i64) {
    if data.button_type != ButtonType::Primary && data.button_type != ButtonType::Default
        || data.loading
    {
        return;
    }
    data.wave = motion::Animated::start(
        0.0,
        1.0,
        now,
        motion::Transition {
            duration_ms: 600,
            easing: easing::Easing::Linear,
            delay_ms: 0,
        },
    );
}

pub fn set_enabled(node: &mut RetainedNode, enabled: bool, theme: Theme) {
    if node.enabled == enabled {
        return;
    }
    node.enabled = enabled;
    let data = match &mut node.data {
        NodeData::Button(data) => data,
        _ => return,
    };
    if !enabled {
        data.hovered = false;
        data.pressed = false;
        data.focused = false;
        data.hover = motion::Animated::at(0.0);
        data.press = motion::Animated::at(0.0);
        data.scale.spring.jump(0.0);
        data.wave = motion::Animated::at(1.0);
        data.hover_t = 0.0;
        data.press_t = 0.0;
        data.wave_t = 1.0;
    }
    let color = colors::text_color(data, enabled, theme);
    let _ = data.ensure_layout(color);
}

fn label_padding(data: &ButtonData) -> f32 {
    if data.label_padding > 0.0 {
        data.label_padding
    } else {
        horizontal_padding(data.size, data.button_type)
    }
}

/// An icon or the loading spinner before a label.
fn has_icon_and_label(data: &ButtonData) -> bool {
    (data.icon != Icon::None || data.loading)
        && !data.label.is_empty()
        && !is_caption(data.button_type)
}

/// A loading button with neither label nor icon: only the spinner.
fn spinner_only(data: &ButtonData) -> bool {
    data.loading && data.label.is_empty() && data.icon == Icon::None
}

/// Next to a label the icon matches the text (antd: the button font size).
fn label_icon_size(data: &ButtonData) -> f32 {
    data.icon_size.min(data.font_size + 2.0)
}

/// Icon and label as one group, aligned like a plain label.
fn paint_icon_label(data: &mut ButtonData, rect: Rect, canvas: Canvas, color: u32) {
    let size = label_icon_size(data);
    let padding = label_padding(data);
    let align = data.text_align;
    let icon = data.icon;
    let (loading, turn) = (data.loading, data.spin_t);
    let Some(layout) = data.ensure_layout(color) else {
        return;
    };
    let width = size + ICON_GAP + layout.metrics().longest_line;
    let x = match align {
        text::Align::Left => rect.x + padding,
        text::Align::Right => rect.right() - width - padding,
        text::Align::Center => rect.x + (rect.width - width) * 0.5,
    };
    let cy = rect.y + rect.height * 0.5;
    if loading {
        spinner::paint(canvas, x + size * 0.5, cy, size, turn, color);
    } else {
        icons::paint(canvas, icon, x + size * 0.5, cy, size, color, None);
    }
    layout.paint_label(
        canvas,
        x + size + ICON_GAP,
        rect.y + (rect.height - layout.metrics().height) * 0.5,
    );
}

fn paint_icon(data: &ButtonData, rect: Rect, canvas: Canvas, color: u32) {
    let size = data.icon_size.min(rect.width.min(rect.height));
    // antd: the loading spinner replaces the icon
    if data.loading {
        let size = label_icon_size(data).min(size);
        let (cx, cy) = (rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
        spinner::paint(canvas, cx, cy, size, data.spin_t, color);
        return;
    }
    // caption glyphs: 1px hairlines on the pixel grid, like Segoe Fluent Icons
    let stroke = if is_caption(data.button_type) {
        Some(1.0)
    } else {
        None
    };
    let cx = rect.x + rect.width * 0.5;
    let cy = rect.y + rect.height * 0.5;
    if stroke.is_some() {
        icons::paint(
            canvas,
            data.icon,
            cx.floor() + 0.5,
            cy.floor() + 0.5,
            size,
            color,
            stroke,
        );
    } else {
        icons::paint(canvas, data.icon, cx, cy, size, color, None);
    }
}
