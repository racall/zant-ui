//! Native horizontal slider. The spring only affects presentation, never the
//! value reported to the application.
use crate::core::events::Key;
use crate::core::geometry::{Rect, Size};
use crate::core::node::{NodeData, RetainedNode};
use crate::motion::AppleSpring;
use crate::motion::track::{TimedSpring, Track};
use crate::renderer::canvas::{Canvas, Glass};
use crate::renderer::material::{self, opacity};
use crate::theme::{Theme, concentric_radius, tokens};
use crate::ui::SliderOptions;

pub use crate::core::node::SliderData;
use crate::core::node::SliderRange;

/// Natural dimensions before flex allocation and style overrides.
pub(crate) fn natural_size(theme: Theme) -> Size {
    Size {
        width: 160.0,
        height: theme.control_height.max(28.0),
    }
}

fn normalize(o: &SliderOptions) -> SliderRange {
    let mut o = SliderRange {
        min: o.min,
        max: o.max,
        step: o.step,
        value: o.value,
    };
    if !o.min.is_finite() {
        o.min = 0.0;
    }
    if !o.max.is_finite() || o.max < o.min || !(o.max - o.min).is_finite() {
        o.max = o.min;
    }
    if !o.step.is_finite() || o.step < 0.0 {
        o.step = 0.0;
    }
    o.value = snap(&o, o.value);
    o
}

fn snap(o: &SliderRange, v: f32) -> f32 {
    if v.is_nan() || v <= o.min {
        return o.min;
    }
    if v >= o.max {
        return o.max;
    }
    if o.step == 0.0 {
        return v;
    }
    let steps = (f64::from(v - o.min) / f64::from(o.step)).round();
    let nearest = f64::from(o.min) + steps * f64::from(o.step);
    if f64::from(o.max - v) < (nearest - f64::from(v)).abs() {
        o.max
    } else {
        (nearest as f32).clamp(o.min, o.max)
    }
}

fn ratio(o: &SliderRange) -> f64 {
    if o.max > o.min {
        f64::from((o.value - o.min) / (o.max - o.min))
    } else {
        0.0
    }
}

impl SliderData {
    pub(crate) fn new(o: &SliderOptions) -> Self {
        let range = normalize(o);
        let mut thumb = Track::new(ratio(&range));
        thumb.position.spring.set_preset(AppleSpring::Interactive);
        Self {
            range,
            on_change: o.on_change.clone(),
            thumb,
            hovered: false,
            focus_visible: false,
            hover: TimedSpring::new(0.0, AppleSpring::Press),
        }
    }

    pub(crate) fn patch(&mut self, o: &SliderOptions) -> bool {
        let old = ratio(&self.range);
        self.range = normalize(o);
        self.on_change.clone_from(&o.on_change);
        if o.disabled {
            self.hovered = false;
            self.focus_visible = false;
        }
        old != ratio(&self.range)
    }

    pub(crate) fn animate(&mut self, now: i64) -> bool {
        let moving = self.thumb.tick(ratio(&self.range), now);
        self.hover.tick(f64::from(self.hovered), now) || moving
    }

    pub(crate) fn change(&mut self, value: f32) -> bool {
        let next = snap(&self.range, value);
        if next == self.range.value {
            return false;
        }
        self.range.value = next;
        true
    }

    pub(crate) fn key(&self, key: Key) -> Option<f32> {
        let o = &self.range;
        let step = if o.step > 0.0 {
            o.step
        } else {
            (o.max - o.min) * 0.01
        };
        Some(match key {
            Key::Home => o.min,
            Key::End => o.max,
            Key::Left | Key::Down if o.value == o.max && o.step > 0.0 => {
                // A decimal endpoint can round back to max (0.55 / 0.01
                // is just over 55). Skip that duplicate, but keep a real
                // partial final interval reachable in both directions.
                let min = f64::from(o.min);
                let step = f64::from(step);
                let n = ((f64::from(o.max) - min) / step).floor();
                let last = (min + n * step) as f32;
                if last < o.max {
                    last
                } else {
                    (min + (n - 1.0) * step) as f32
                }
            }
            Key::Left | Key::Down => o.value - step,
            Key::Right | Key::Up => o.value + step,
            _ => return None,
        })
    }

    pub(crate) fn pointer(&mut self, r: Rect, x: f32, now: i64, down: bool, up: bool) -> f32 {
        let (left, length, radius) = geometry(r);
        let center = left + length * self.thumb.value();
        if down {
            let origin = if (x - center).abs() <= radius {
                center
            } else {
                x
            };
            self.thumb.begin(x, origin, now);
        }
        let drag = self.thumb.drag.as_mut().expect("captured slider");
        let at = drag.sample(x, now);
        if up {
            self.thumb.drag = None;
        }
        let o = &self.range;
        // Grabbing a stationary thumb must not round-trip a continuous
        // value through screen coordinates and fire a spurious callback.
        if length <= 0.0 || (at == center && !self.thumb.position.spring.is_animating()) {
            return o.value;
        }
        let t = ((at - left) / length).clamp(0.0, 1.0);
        if t == 1.0 {
            o.max
        } else {
            o.min + (o.max - o.min) * t
        }
    }
}

fn geometry(r: Rect) -> (f32, f32, f32) {
    let radius = 9.0_f32.min(r.width.min(r.height) * 0.5).max(0.0);
    (r.x + radius, r.width - 2.0 * radius, radius)
}

pub(crate) fn paint(node: &RetainedNode, canvas: Canvas, theme: Theme) {
    let NodeData::Slider(data) = &node.data else {
        return;
    };
    let r = node.bounds;
    let (left, length, radius) = geometry(r);
    if radius <= 0.0 {
        return;
    }
    let cy = r.y + r.height * 0.5;
    let fill = length * data.thumb.value().clamp(0.0, 1.0);
    let cx = left + fill;
    let enabled = node.enabled;
    if theme.apple_controls {
        let dark = tokens::is_dark(theme);
        let lift = if enabled { data.thumb.lifted() } else { 0. };
        let outer = Rect::init(
            r.x,
            cy - r.height.min(26.) * 0.5,
            r.width,
            r.height.min(26.),
        );
        if node.visual.background.is_none() {
            let bg = opacity(material::chrome(theme), enabled);
            if enabled {
                material::Background::Chrome.paint(canvas, outer, outer.height * 0.5, bg, theme);
            } else {
                canvas.fill_round_rect(outer, outer.height * 0.5, bg);
            }
        }
        if enabled && data.hover.spring.value() > 0. {
            material::rim(
                canvas,
                outer,
                outer.height * 0.5,
                dark,
                data.hover.spring.value() as f32,
            );
        }
        if enabled && data.focus_visible {
            material::focus(canvas, outer, outer.height * 0.5, theme);
        }
        let rail = radius.min(2.5);
        canvas.fill_round_rect(
            Rect::init(left, cy - rail, length, rail * 2.),
            rail,
            opacity(theme.color_fill, enabled),
        );
        if fill > 0. {
            canvas.fill_round_rect(
                Rect::init(left, cy - rail, fill, rail * 2.),
                rail,
                opacity(
                    tokens::lerp(
                        theme.color_primary,
                        theme.color_primary_hover,
                        data.hover.spring.value() as f32,
                    ),
                    enabled,
                ),
            );
        }
        let half = radius * (1. + 0.56 * lift);
        let h = half / material::THUMB_RATIO;
        let knob = Rect::init(cx - half, cy - h, half * 2., h * 2.);
        if enabled {
            material::elevation(canvas, knob, h, dark, false);
        }
        if !canvas.lens(knob, h, lift, Glass::Convex, theme.color_text_light, dark) {
            canvas.fill_round_rect(knob, h, opacity(theme.color_text_light, enabled));
        }
        return;
    }
    let color = if enabled {
        tokens::lerp(
            theme.color_primary,
            theme.color_primary_hover,
            data.hover.spring.value() as f32,
        )
    } else {
        theme.color_text_disabled
    };
    let rail = 2.0_f32.min(radius);
    canvas.fill_round_rect(
        Rect::init(left - rail, cy - rail, length + rail * 2.0, rail * 2.0),
        rail,
        theme.color_fill,
    );
    if fill > 0.0 {
        canvas.fill_round_rect(
            Rect::init(left - rail, cy - rail, fill + rail, rail * 2.0),
            rail,
            color,
        );
    }
    let lift = data.thumb.lifted();
    let radius = radius + lift;
    let knob = |r: f32| Rect::init(cx - r, cy - r, 2.0 * r, 2.0 * r);
    if enabled && data.focus_visible {
        canvas.stroke_round_rect(knob(radius + 3.0), radius + 3.0, theme.color_primary, 2.0);
    }
    if enabled
        && canvas.glass(
            knob(radius),
            radius,
            lift,
            Glass::Convex,
            theme.color_text_light,
        )
    {
        return;
    }
    let mut shadow = knob(radius + 1.0);
    shadow.y += 1.0;
    canvas.fill_round_rect(shadow, radius + 1.0, theme.color_fill_secondary);
    canvas.fill_round_rect(knob(radius), radius, theme.color_text_disabled);
    let inner = concentric_radius(radius, 1.0);
    canvas.fill_round_rect(
        knob(inner),
        inner,
        if enabled {
            theme.color_text_light
        } else {
            theme.color_bg_elevated
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuous_grab_does_not_emit_a_rounded_value() {
        let mut data = SliderData::new(&SliderOptions {
            value: 13.37,
            step: 0.0,
            ..Default::default()
        });
        let bounds = Rect::init(100.0, 0.0, 218.0, 32.0);
        let x = 109.0 + 2.0 * data.range.value + 4.0;
        for (down, up) in [(true, false), (false, true)] {
            let value = data.pointer(bounds, x, 0, down, up);
            assert!(!data.change(value));
        }
        assert_eq!(data.key(Key::Right), Some(14.37));
    }

    #[test]
    fn decimal_step_can_leave_the_maximum() {
        let mut data = SliderData::new(&SliderOptions {
            min: 0.0,
            max: 0.55,
            value: 0.55,
            step: 0.01,
            ..Default::default()
        });
        assert!(data.change(data.key(Key::Left).unwrap()));
        assert!((data.range.value - 0.54).abs() < f32::EPSILON);
        assert!(data.change(data.key(Key::Right).unwrap()));
        assert_eq!(data.range.value, 0.55);
    }

    #[test]
    fn partial_last_step_and_degenerate_ranges_are_bounded() {
        let mut data = SliderData::new(&SliderOptions {
            min: -1.0,
            max: 1.0,
            value: 0.99,
            step: 0.75,
            ..Default::default()
        });
        assert_eq!(data.range.value, 1.0);
        assert!(data.change(data.key(Key::Left).unwrap()));
        assert_eq!(data.range.value, 0.5);
        assert!(data.change(data.key(Key::Right).unwrap()));
        assert_eq!(data.range.value, 1.0);
        for max in [-2.0, -1.0, f32::NAN] {
            data.patch(&SliderOptions {
                min: -1.0,
                max,
                ..Default::default()
            });
            assert_eq!(ratio(&data.range), 0.0);
            assert!(!data.change(10.0));
        }
    }
}
