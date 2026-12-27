//! Native ARGB mapping of Apple Design & Animation's apple-tokens.css.
//! Keep the public Theme layout and the Ant metrics used by existing controls.
#![forbid(unsafe_code)]

use super::tokens::{Theme, is_dark, lerp, with_alpha};

/// Four label tiers, from body text to low-emphasis decoration. The separate
/// `color_text_light` stays white for labels on solid action buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Labels {
    pub primary: u32,
    pub secondary: u32,
    pub tertiary: u32,
    pub quaternary: u32,
}

pub fn labels(theme: &Theme) -> Labels {
    Labels {
        primary: theme.color_text,
        secondary: theme.color_text_secondary,
        tertiary: theme.color_text_disabled,
        quaternary: with_alpha(theme.color_text, 0x2e),
    }
}

/// Foreground for an action on `color_primary_bg`.
pub fn tinted_ink(theme: &Theme) -> u32 {
    if is_dark(*theme) && theme.color_primary == DARK_BLUE {
        0xff409cff
    } else {
        theme.color_primary
    }
}

/// Inner radius sharing the outer corner's centre, in logical pixels.
pub fn concentric_radius(outer: f32, padding: f32) -> f32 {
    (outer - padding.max(0.0)).max(0.0)
}

pub fn apple_light() -> Theme {
    palette(false)
}

pub fn apple_dark() -> Theme {
    palette(true)
}

const DARK_BLUE: u32 = 0xff0a84ff;

fn palette(dark: bool) -> Theme {
    let pick = |light, night| if dark { night } else { light };
    let ink = pick(0xff000000, 0xffffffff);
    let blue = pick(0xff007aff, DARK_BLUE);
    let green = pick(0xff34c759, 0xff30d158);
    let orange = pick(0xffff9500, 0xffff9f0a);
    let red = pick(0xffff3b30, 0xffff453a);
    let base = pick(0xfff5f5f7, 0xff1c1c1e);
    let elevated = pick(0xffffffff, 0xff2c2c2e);
    let hairline = with_alpha(ink, if dark { 26 } else { 20 });
    // Derived control states and tag pairs are framework mappings. Use
    // darker text on light status tints and lighter text on dark tints.
    let hover = |accent| lerp(accent, 0xffffffff, 0.12);
    let pressed = |accent| lerp(accent, 0xff000000, 0.16);
    let status_bg = |accent| with_alpha(accent, if dark { 41 } else { 26 });
    let status_text = |accent| lerp(accent, ink, if dark { 0.4 } else { 0.5 });
    Theme {
        apple_controls: true,
        color_primary: blue,
        color_primary_hover: hover(blue),
        color_primary_active: pick(0xff0074ef, 0xff0079f5),
        color_primary_bg: with_alpha(blue, if dark { 66 } else { 36 }),
        color_text: with_alpha(ink, if dark { 235 } else { 224 }),
        color_text_secondary: with_alpha(ink, 153),
        color_text_disabled: with_alpha(ink, 77),
        color_bg_base: base,
        color_bg_layout: base,
        color_bg_container: elevated,
        color_bg_elevated: elevated,
        color_fill: with_alpha(ink, if dark { 46 } else { 38 }),
        color_fill_secondary: with_alpha(ink, if dark { 20 } else { 13 }),
        color_fill_tertiary: with_alpha(ink, if dark { 15 } else { 10 }),
        color_fill_quaternary: with_alpha(ink, if dark { 10 } else { 5 }),
        color_border: hairline,
        color_border_secondary: hairline,
        color_split: hairline,
        color_success: green,
        color_success_bg: status_bg(green),
        color_success_text: status_text(green),
        color_warning: orange,
        color_warning_bg: status_bg(orange),
        color_warning_text: status_text(orange),
        color_error: red,
        color_error_hover: hover(red),
        color_error_active: pressed(red),
        color_error_bg: status_bg(red),
        color_error_text: status_text(red),
        border_radius_sm: 6.0,
        border_radius: 10.0,
        border_radius_lg: 14.0,
        ..Theme::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::tokens::{alpha, ant_light};

    #[test]
    fn apple_surfaces_and_semantic_states() {
        let light = apple_light();
        let dark = apple_dark();
        assert_eq!(Theme::default(), ant_light());
        assert!(!is_dark(light));
        assert!(is_dark(dark));
        for (theme, expected) in [
            (
                light,
                [
                    0xff007aff, 0xfff5f5f7, 0xffffffff, 0x14000000, 0xff34c759, 0xffff9500,
                    0xffff3b30,
                ],
            ),
            (
                dark,
                [
                    0xff0a84ff, 0xff1c1c1e, 0xff2c2c2e, 0x1affffff, 0xff30d158, 0xffff9f0a,
                    0xffff453a,
                ],
            ),
        ] {
            assert_eq!(
                [
                    theme.color_primary,
                    theme.color_bg_base,
                    theme.color_bg_elevated,
                    theme.color_border,
                    theme.color_success,
                    theme.color_warning,
                    theme.color_error
                ],
                expected
            );
            assert_eq!(theme.color_bg_container, theme.color_bg_elevated);
            assert_eq!(theme.color_bg_layout, theme.color_bg_base);
            assert_eq!(theme.color_split, theme.color_border);
            assert_eq!(theme.color_border_secondary, theme.color_border);
            assert_eq!(theme.color_text_light, 0xffffffff);
            assert_ne!(theme.color_primary, theme.color_primary_hover);
            assert_ne!(theme.color_primary_hover, theme.color_primary_active);
            assert!(alpha(theme.color_fill_secondary) < alpha(theme.color_fill));
            assert_eq!(
                [
                    theme.border_radius_sm,
                    theme.border_radius,
                    theme.border_radius_lg
                ],
                [6., 10., 14.]
            );
        }
        assert_eq!(light.color_primary_bg, 0x24007aff);
        assert_eq!(dark.color_primary_bg, 0x420a84ff);
        assert_eq!(tinted_ink(&dark), 0xff409cff);
    }

    #[test]
    fn label_opacities_and_concentric_corners() {
        assert_eq!(
            labels(&apple_light()),
            Labels {
                primary: 0xe0000000,
                secondary: 0x99000000,
                tertiary: 0x4d000000,
                quaternary: 0x2e000000,
            }
        );
        assert_eq!(
            labels(&apple_dark()),
            Labels {
                primary: 0xebffffff,
                secondary: 0x99ffffff,
                tertiary: 0x4dffffff,
                quaternary: 0x2effffff,
            }
        );
        assert_eq!(concentric_radius(14., 8.), 6.);
        assert_eq!(concentric_radius(10., 12.), 0.);
    }
}
