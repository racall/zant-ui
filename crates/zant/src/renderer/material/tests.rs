use super::*;
use crate::components::button::colors;
use crate::core::node::{ButtonData, ButtonType};
use crate::renderer::{
    renderer::Renderer,
    text::{Style, TextLayout},
};
use crate::theme::{apple_dark, apple_light};

fn luminance(color: u32) -> f32 {
    let linear = |byte: u8| {
        let v = f32::from(byte) / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(tokens::red(color))
        + 0.7152 * linear(tokens::green(color))
        + 0.0722 * linear(tokens::blue(color))
}
fn check(bg: u32, ink: u32) {
    let a = luminance(bg) + 0.05;
    let b = luminance(over(bg, ink)) + 0.05;
    let ratio = a.max(b) / a.min(b);
    assert!(ratio >= 4.5, "{ink:08x} on {bg:08x} has contrast {ratio}");
}
fn over(bg: u32, fg: u32) -> u32 {
    tokens::lerp(bg, fg, f32::from(tokens::alpha(fg)) / 255.)
}
#[test]
fn control_contrast_over_backdrops() {
    for theme in [apple_light(), apple_dark()] {
        let mut r = Renderer::create_raster(160, 100).unwrap();
        for bg in [
            0xff000000,
            0xffffffff,
            theme.color_bg_base,
            0xff097dce,
            0xffff4088,
            0xffffae00,
            0xff45f182,
        ] {
            for button_type in [ButtonType::Default, ButtonType::Primary] {
                let c = colors::colors(
                    &ButtonData {
                        button_type,
                        ..Default::default()
                    },
                    true,
                    theme,
                );
                for (hover, press) in [(0., 0.), (1., 0.), (1., 1.)] {
                    let (fill, _, ink) = c.at(hover, press);
                    check(over(bg, fill), ink);
                }
            }
            let ink = if is_dark(theme) {
                0xffffffff
            } else {
                0xff000000
            };
            check(selection(theme), ink);
            check(over(bg, chrome(theme)), ink);
            let c = r.begin(1.).unwrap();
            c.clear(bg);
            Background::Panel.paint(
                c,
                Rect::init(8., 8., 144., 74.),
                SHEET,
                theme.color_bg_elevated,
                theme,
            );
            r.end();
            check(r.pixel_at(80, 45).unwrap(), theme.color_text);
        }
    }
}

#[test]
fn single_line_ink_center() {
    for scale in [1., 1.25, 2.] {
        for sample in ["Save", "保存", "Save 保存"] {
            let mut r = Renderer::create_raster(260, 80).unwrap();
            let c = r.begin(scale).unwrap();
            c.clear(0xffffffff);
            let layout = TextLayout::init(
                sample,
                Style {
                    color: 0xff000000,
                    ..Default::default()
                },
                120.,
            )
            .unwrap();
            layout.paint_label(c, 4., 16. - layout.metrics().height * 0.5);
            r.end();
            let mut rows =
                (0..80).filter(|&y| (0..260).any(|x| r.pixel_at(x, y).unwrap() & 255 < 224));
            let first = rows.next().unwrap();
            let last = rows.next_back().unwrap();
            let center = (first + last + 1) as f32 * 0.5;
            assert!(
                (center - 16. * scale).abs() <= 0.5,
                "{sample} at {scale}x: {center}"
            );
        }
    }
}

#[test]
fn no_backdrop_bleed_at_clipped_corners() {
    let mut r = Renderer::create_raster(280, 140).unwrap();
    for profile in [Glass::Lip, Glass::Convex, Glass::Frosted] {
        let c = r.begin(2.).unwrap();
        c.clear(0xff0000ff);
        let _ = c.glass(Rect::init(0., 0., 140., 70.), 32., 1., profile, 0xffffffff);
        c.clear(0xffcc2222);
        for (x, y) in [(-6., -4.), (96., -4.), (-6., 46.), (96., 46.)] {
            let _ = c.glass(Rect::init(x, y, 50., 28.), 14., 1., profile, 0xffffffff);
        }
        r.end();
        for y in 0..140 {
            for x in 0..280 {
                let p = r.pixel_at(x, y).unwrap();
                assert!(tokens::blue(p) <= tokens::red(p));
            }
        }
    }
}

#[test]
fn displacement_is_monotone_and_bounded_at_each_rim_sample() {
    // Normalize the ramp with matching black/white renders so specular
    // lighting and the resting tint cancel out of the measured displacement.
    for profile in [Glass::Lip, Glass::Convex] {
        let scan = |mode: u32| {
            let mut r = Renderer::create_raster(400, 200).unwrap();
            let c = r.begin(1.).unwrap();
            c.clear(if mode == 1 { 0xffffffff } else { 0xff000000 });
            if mode == 2 {
                for x in 0..64 {
                    c.fill_rect(
                        Rect::init(x as f32, 0., 1., 200.),
                        0xff000000 + 0x010101 * 4 * x,
                    );
                }
            }
            let drawn = c.glass(Rect::init(4., 4., 390., 192.), 96., 1., profile, 0xffffffff);
            assert_eq!(
                drawn,
                c.glass_stats().ready && crate::motion::motion::enabled()
            );
            r.end();
            (4..48)
                .map(|x| f32::from(tokens::red(r.pixel_at(x, 100).unwrap())))
                .collect::<Vec<_>>()
        };
        let (black, white, ramp) = (scan(0), scan(1), scan(2));
        let coords: Vec<_> = (0..ramp.len())
            .map(|i| 63.75 * (ramp[i] - black[i]) / (white[i] - black[i]))
            .collect();
        for pair in coords.windows(3) {
            let stretch = (pair[2] - pair[0]) * 0.5;
            assert!((0.0..=2.).contains(&stretch), "{profile:?}: {pair:?}");
        }
    }
}

#[test]
fn panel_reuses_backdrop_storage() {
    let mut r = Renderer::create_raster(1300, 850).unwrap();
    let start = std::time::Instant::now();
    for i in 1..=20 {
        let c = r.begin(2.).unwrap();
        c.clear(0xff8768cc);
        Background::Panel.paint(
            c,
            Rect::init(64., 50., 520., 310.),
            DIALOG,
            0xff2c2c2e,
            apple_dark(),
        );
        let stats = c.glass_stats();
        let active = u32::from(stats.ready && crate::motion::motion::enabled());
        assert_eq!((stats.allocations, stats.passes), (active, active * i));
        r.end();
    }
    eprintln!(
        "520x310 pt frosted panel at 2x, CPU {:.2} ms/frame",
        start.elapsed().as_secs_f64() * 50.
    );
}
