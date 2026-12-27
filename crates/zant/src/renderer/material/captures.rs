//! Set ZANT_STAGE3_DIR and optionally ZANT_GLASS_PHOTO. Repaint actual
//! independently driven trees over a shared backdrop at 2x.
use super::{
    Canvas, Rect, Theme, is_dark,
    states::{H, W, scene},
};
use crate::renderer::{
    renderer::Renderer,
    text::{Style, TextLayout, Weight},
};
use crate::theme::{apple_dark, apple_light};

fn label(c: Canvas, text: &str, x: f32, y: f32, size: f32, color: u32) {
    let l = TextLayout::init(
        text,
        Style {
            font_size: size,
            color,
            weight: Weight::Semibold,
            ..Default::default()
        },
        1200.,
    )
    .unwrap();
    l.paint_label(
        c,
        x - l.metrics().longest_line * 0.5,
        y - l.metrics().height * 0.5,
    );
}
fn spectrum(c: Canvas, r: Rect) {
    c.save();
    c.clip_rect(r);
    let colors = [
        0xff07aba9, 0xff007ddd, 0xff4373fe, 0xff784be8, 0xffb542cd, 0xffea2880, 0xffff5946,
        0xffff9228,
    ];
    let step = (r.width + r.height * 0.5) / 8.;
    for (i, color) in colors.into_iter().enumerate() {
        let x = r.x + (i as f32 + 0.5) * step;
        c.draw_line(
            x + step,
            r.y - 2. * step,
            x - r.height * 0.5 - step,
            r.bottom() + 2. * step,
            color,
            step,
        );
        c.draw_line(
            x + step,
            r.y - 2. * step,
            x - r.height * 0.5 - step,
            r.bottom() + 2. * step,
            0x32ffffff,
            step * 0.26,
        );
    }
    c.restore();
}
fn cell(c: Canvas, t: Theme, row: usize, state: usize, x: f32, y: f32, scale: f32) {
    let mut rt = scene(t, row, state, scale > 1.);
    c.save();
    c.translate(x, y);
    c.scale(scale, scale);
    c.translate(-W * 0.5, -H * 0.5 + if row == 4 { 4. } else { 0. });
    rt.tree.paint(c);
    c.restore();
}

fn matrix(c: Canvas, t: Theme, colorful: bool) {
    let ink = t.color_text;
    label(
        c,
        if colorful { "Spectrum" } else { "Neutral" },
        96.,
        38.,
        18.,
        ink,
    );
    for (i, s) in ["Rest", "Hover", "Pressed", "Active", "Focused", "Disabled"]
        .iter()
        .enumerate()
    {
        label(c, s, 260. + i as f32 * W, 38., 14., ink);
    }
    if colorful {
        spectrum(c, Rect::init(168., 72., 1104., 486.));
    }
    for (row, (name, y)) in [
        ("Button", 104.),
        ("Switch", 158.),
        ("Slider", 212.),
        ("Segmented", 266.),
        ("Tabs", 324.),
        ("Dropdown", 402.),
        ("Sheet", 504.),
    ]
    .into_iter()
    .enumerate()
    {
        label(c, name, 96., y, 14., ink);
        for i in 0..6 {
            cell(c, t, row, i, 260. + i as f32 * W, y, 1.);
        }
    }
}
fn details(c: Canvas, t: Theme) {
    let photo = std::env::var_os("ZANT_GLASS_PHOTO")
        .map(|path| crate::image::Image::thumbnail(&std::fs::read(path).unwrap(), 1200).unwrap());
    for (i, s) in ["Neutral", "Spectrum", "Photo", "Checkerboard", "Text"]
        .into_iter()
        .enumerate()
    {
        let x = 152. + i as f32 * 244.;
        label(
            c,
            if i == 2 && photo.is_none() {
                "Stripes"
            } else {
                s
            },
            x + 122.,
            36.,
            15.,
            t.color_text,
        );
        let r = Rect::init(x, 68., 244., 630.);
        c.save();
        c.clip_rect(r);
        match i {
            1 => spectrum(c, r),
            2 => {
                if let Some(p) = &photo {
                    p.draw_rect(c, r, 0., 0);
                } else {
                    spectrum(c, r);
                }
            }
            3 => {
                for j in 0..53 {
                    for k in 0..21 {
                        if (j + k) % 2 == 1 {
                            c.fill_rect(
                                Rect::init(x + k as f32 * 12., 68. + j as f32 * 12., 12., 12.),
                                t.color_text,
                            );
                        }
                    }
                }
            }
            4 => {
                for l in 0..40 {
                    label(
                        c,
                        "0123   Type   Bright   文字   Aa",
                        x + 122.,
                        76. + 16. * l as f32,
                        14.,
                        t.color_text,
                    );
                }
            }
            _ => {}
        }
        c.restore();
    }
    for (j, (s, row, y)) in [
        ("Switch", 1, 130.),
        ("Slider", 2, 244.),
        ("Segmented", 3, 358.),
        ("Tabs", 4, 472.),
        ("Sheet", 6, 608.),
    ]
    .into_iter()
    .enumerate()
    {
        label(c, s, 80., y - 10., 15., t.color_text);
        label(
            c,
            ["Lip", "Convex", "Convex", "Convex", "Frost"][j],
            80.,
            y + 12.,
            12.,
            t.color_text_secondary,
        );
        for i in 0..5 {
            cell(
                c,
                t,
                row,
                if row == 6 { 3 } else { 2 },
                274. + i as f32 * 244.,
                y,
                1.5,
            );
        }
    }
}
#[test]
fn render_comparison() {
    let Some(dir) = std::env::var_os("ZANT_STAGE3_DIR") else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    for t in [apple_light(), apple_dark()] {
        let mode = if is_dark(t) { "dark" } else { "light" };
        for (prefix, w, h) in [
            ("", 1300, 586),
            ("states-matrix-", 1300, 586),
            ("glass-closeup-", 1400, 724),
        ] {
            let mut r = Renderer::create_raster(w * 2, h * 2).unwrap();
            let c = r.begin(2.).unwrap();
            c.clear(t.color_bg_base);
            if prefix.starts_with("glass") {
                details(c, t);
            } else {
                matrix(c, t, !prefix.is_empty());
            }
            r.end();
            let path = std::path::Path::new(&dir).join(format!("stage3-{prefix}{mode}.png"));
            assert!(r.write_png(path.to_str().unwrap()));
        }
    }
}
