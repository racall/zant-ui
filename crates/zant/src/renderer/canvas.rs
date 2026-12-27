//! `Canvas` is a thin handle over the Skia canvas the native host hands to the
//! frame callback. It is `Copy`: the native canvas outlives
//! every handle used during one frame.

use crate::core::geometry::Rect;
use zant_sys::skia as ffi;

/// Clear interactive bezels or a frosted surface with a narrow lip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glass {
    Lip,
    Convex,
    Frosted,
}

/// A drawing context for one frame.
#[derive(Clone, Copy, Debug)]
pub struct Canvas {
    handle: *mut ffi::ZantCanvas,
}

impl Canvas {
    /// Wraps the canvas pointer passed to `Host::draw`.
    pub fn from_opaque(handle: *mut ffi::ZantCanvas) -> Canvas {
        Canvas { handle }
    }

    /// The raw pointer, for the few places that pass it back to the native side
    /// (rich text painting, PDF tiles).
    pub fn handle(&self) -> *mut ffi::ZantCanvas {
        self.handle
    }

    pub fn save(&self) {
        // SAFETY: `handle` is the live canvas of the current frame.
        unsafe { ffi::zant_canvas_save(self.handle) }
    }

    pub fn restore(&self) {
        // SAFETY: matches an earlier `save` on the same canvas.
        unsafe { ffi::zant_canvas_restore(self.handle) }
    }

    pub fn translate(&self, x: f32, y: f32) {
        // SAFETY: live canvas handle.
        unsafe { ffi::zant_canvas_translate(self.handle, x, y) }
    }

    pub fn scale(&self, sx: f32, sy: f32) {
        // SAFETY: live canvas handle.
        unsafe { ffi::zant_canvas_scale(self.handle, sx, sy) }
    }

    /// Draws into an offscreen layer composited with `alpha` on `restore()`.
    pub fn save_layer_alpha(&self, bounds: Rect, alpha: f32) {
        // SAFETY: live canvas handle.
        unsafe {
            ffi::zant_canvas_save_layer_alpha(
                self.handle,
                bounds.x,
                bounds.y,
                bounds.width,
                bounds.height,
                alpha,
            )
        }
    }

    pub fn clip_rect(&self, rect: Rect) {
        // SAFETY: live canvas handle.
        unsafe { ffi::zant_canvas_clip_rect(self.handle, rect.x, rect.y, rect.width, rect.height) }
    }

    pub fn clear(&self, color: u32) {
        // SAFETY: live canvas handle.
        unsafe { ffi::zant_canvas_clear(self.handle, color) }
    }

    pub fn fill_rect(&self, rect: Rect, color: u32) {
        // SAFETY: live canvas handle.
        unsafe {
            ffi::zant_canvas_fill_rect(self.handle, rect.x, rect.y, rect.width, rect.height, color)
        }
    }

    pub fn fill_round_rect(&self, rect: Rect, radius: f32, color: u32) {
        // SAFETY: live canvas handle.
        unsafe {
            ffi::zant_canvas_fill_round_rect(
                self.handle,
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                radius,
                color,
            )
        }
    }

    /// Samples the current backdrop before foreground painting. Returns false
    /// without drawing when idle, unsupported or reduced. Paint the regular
    /// solid control in that case. `solid` is the opaque resting tint.
    #[must_use]
    pub fn glass(&self, rect: Rect, radius: f32, lift: f32, profile: Glass, solid: u32) -> bool {
        self.lens(rect, radius, lift, profile, solid, false)
    }

    #[must_use]
    pub fn lens(
        &self,
        rect: Rect,
        radius: f32,
        lift: f32,
        profile: Glass,
        solid: u32,
        dark: bool,
    ) -> bool {
        if lift <= 0.001 || !crate::motion::motion::enabled() {
            return false;
        }
        let spec = super::material::optics(profile, rect, dark);
        let bounds = ffi::ZantRect {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        };
        // SAFETY: live canvas handle. The bridge owns the cached scratch surface.
        unsafe { ffi::zant_canvas_glass(self.handle, bounds, radius, lift, spec, solid) }
    }

    /// Cumulative native lens counters for the current rendering surface.
    pub fn glass_stats(&self) -> ffi::ZantGlassStats {
        // SAFETY: live canvas handle, counters are returned by value.
        unsafe { ffi::zant_canvas_glass_stats(self.handle) }
    }

    pub fn shadow_round_rect(&self, rect: Rect, radius: f32, color: u32, blur: f32) {
        // SAFETY: live canvas handle.
        unsafe {
            ffi::zant_canvas_shadow_round_rect(
                self.handle,
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                radius,
                color,
                blur,
            )
        }
    }

    pub fn stroke_round_rect(&self, rect: Rect, radius: f32, color: u32, width: f32) {
        // SAFETY: live canvas handle.
        unsafe {
            ffi::zant_canvas_stroke_round_rect(
                self.handle,
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                radius,
                color,
                width,
            )
        }
    }

    pub fn draw_line(&self, x0: f32, y0: f32, x1: f32, y1: f32, color: u32, width: f32) {
        // SAFETY: live canvas handle.
        unsafe { ffi::zant_canvas_draw_line(self.handle, x0, y0, x1, y1, color, width) }
    }

    pub fn draw_text_layout(&self, layout: &crate::renderer::text::TextLayout, x: f32, y: f32) {
        // SAFETY: both handles belong to the current frame; the layout is alive.
        unsafe {
            ffi::zant_canvas_draw_text_layout(self.handle, layout.handle(), x, y);
        }
    }
}

impl Canvas {
    /// Single-line glyph run with per-character font fallback (`y` is the
    /// baseline); `scale_y` stretches glyphs vertically around it.
    #[allow(clippy::too_many_arguments)] // mirrors the C ABI
    pub fn draw_simple_text(
        &self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        family: crate::renderer::text::Family,
        weight: i32,
        italic: bool,
        color: u32,
        scale_y: f32,
    ) {
        // SAFETY: live canvas handle; the text outlives the call.
        unsafe {
            ffi::zant_canvas_draw_simple_text(
                self.handle,
                text.as_ptr().cast(),
                text.len(),
                x,
                y,
                size,
                family as i32,
                weight,
                i32::from(italic),
                color,
                scale_y,
            )
        }
    }

    /// Fills a polygon (`points` interleaved x/y pairs).
    pub fn fill_path(&self, points: &[[f32; 2]], color: u32) {
        let buffer = interleave(points);
        // SAFETY: live canvas handle; `buffer` holds 2 * points.len() floats.
        unsafe {
            ffi::zant_canvas_fill_path(
                self.handle,
                buffer.as_ptr(),
                i32::try_from(points.len()).unwrap_or(0),
                color,
            )
        }
    }

    /// A negative length closes the corresponding contour.
    pub(crate) fn stroke_contours(
        self,
        points: &[[f32; 2]],
        lengths: &[i32],
        color: u32,
        width: f32,
    ) {
        // SAFETY: both slices outlive the call. The bridge bounds-checks
        // each contour against the number of contiguous point pairs.
        unsafe {
            ffi::zant_canvas_stroke_contours(
                self.handle,
                points.as_flattened().as_ptr(),
                points.len(),
                lengths.as_ptr(),
                lengths.len(),
                color,
                width,
            )
        }
    }

    /// Strokes a polyline / polygon.
    pub fn stroke_path(&self, points: &[[f32; 2]], color: u32, width: f32, closed: bool) {
        let buffer = interleave(points);
        // SAFETY: live canvas handle; `buffer` holds 2 * points.len() floats.
        unsafe {
            ffi::zant_canvas_stroke_path(
                self.handle,
                buffer.as_ptr(),
                i32::try_from(points.len()).unwrap_or(0),
                color,
                width,
                i32::from(closed),
            )
        }
    }
}

fn interleave(points: &[[f32; 2]]) -> Vec<f32> {
    let mut buffer = Vec::with_capacity(points.len() * 2);
    for point in points {
        buffer.push(point[0]);
        buffer.push(point[1]);
    }
    buffer
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::renderer::Renderer;

    #[test]
    fn glass_prewarms_and_reuses_only_active_backdrops() {
        let mut renderer = Renderer::create_raster(200, 100).unwrap();
        let lens = Rect::init(10.0, 5.0, 64.0, 36.0);
        let mut rims = Vec::new();
        for (i, profile) in [Glass::Convex, Glass::Lip, Glass::Frosted]
            .into_iter()
            .enumerate()
        {
            let c = renderer.begin(2.0).unwrap();
            c.clear(0xff000000);
            c.translate(4.0, 2.0);
            for x in (0..100).step_by(4) {
                c.fill_rect(Rect::init(x as f32, 0.0, 2.0, 50.0), 0xffffffff);
            }
            let before = c.glass_stats();
            assert!(before.ready);
            assert_eq!(before.allocations, u32::from(i > 0));
            for lift in [-1.0, 0.0, 0.001] {
                assert!(!c.glass(lens, 18.0, lift, profile, 0xffffffff));
            }
            assert_eq!(c.glass_stats().passes, i as u32);
            assert_eq!(c.glass_stats().allocations, before.allocations);
            assert!(c.glass(lens, 18.0, 1.0, profile, 0xffffffff));
            assert_eq!(c.glass_stats().passes, i as u32 + 1);
            assert_eq!(c.glass_stats().allocations, 1);
            renderer.end();
            let pixel = |x| renderer.pixel_at(x, 50).unwrap() & 255;
            assert_eq!(pixel(27), 255);
            if profile != Glass::Frosted {
                assert_eq!(pixel(99), 255);
                assert!((45..52).contains(&pixel(100)));
            }
            rims.push((28..41).map(pixel).collect::<Vec<_>>());
        }
        assert_ne!(rims[0], rims[1]);
        assert_ne!(rims[0], rims[2]);
    }

    #[test]
    fn glass_accessibility_fallback() {
        // Isolate native startup preferences from concurrent test renderers.
        if std::env::var_os("ZANT_GLASS_FALLBACK_TEST").is_none() {
            for flag in ["ZANT_REDUCE_TRANSPARENCY", "ZANT_NO_MOTION"] {
                let status = std::process::Command::new(std::env::current_exe().unwrap())
                    .args([
                        "--exact",
                        "renderer::canvas::tests::glass_accessibility_fallback",
                    ])
                    .env("ZANT_GLASS_FALLBACK_TEST", "1")
                    .env_remove("ZANT_REDUCE_TRANSPARENCY")
                    .env_remove("ZANT_NO_MOTION")
                    .env(flag, "1")
                    .status()
                    .unwrap();
                assert!(status.success());
            }
            return;
        }
        let mut renderer = Renderer::create_raster(40, 40).unwrap();
        let c = renderer.begin(1.0).unwrap();
        c.clear(0xff123456);
        let rect = Rect::init(0.0, 0.0, 40.0, 40.0);
        assert!(!c.glass(rect, 20.0, 1.0, Glass::Lip, 0xffffffff));
        let stats = c.glass_stats();
        assert!(!stats.ready);
        assert_eq!((stats.passes, stats.allocations), (0, 0));
        renderer.end();
        assert_eq!(renderer.pixel_at(10, 10), Some(0xff123456));
    }

    #[test]
    fn low_dpi_separator_is_one_physical_pixel() {
        let mut renderer = Renderer::create_raster(60, 60).unwrap();
        for scale in [1.0, 1.25] {
            let c = renderer.begin(scale).unwrap();
            c.clear(0xffffffff);
            c.translate(0.23, 0.27);
            c.stroke_round_rect(Rect::init(4.5, 4.5, 32.0, 32.0), 4.0, 0x14000000, 1.0);
            renderer.end();
            let y = (4.77 * scale) as usize;
            assert_eq!(renderer.pixel_at(16, y - 1), Some(0xffffffff));
            assert_eq!(renderer.pixel_at(16, y), Some(0xffe5e5e5));
            assert_eq!(renderer.pixel_at(16, y + 1), Some(0xffffffff));
        }
    }

    #[test]
    fn glass_refreshes_scrolled_backdrops_and_respects_layers() {
        use crate::renderer::text::{Style, TextLayout};
        let text = TextLayout::init(
            "Black and white text · 0123456789",
            Style {
                color: 0xff000000,
                ..Default::default()
            },
            320.0,
        )
        .unwrap();
        let mut r = Renderer::create_raster(640, 400).unwrap();
        // Optional local photo for the visual gate. Keep fixtures out of source control.
        let photo = std::env::var_os("ZANT_GLASS_PHOTO").map(|path| {
            crate::image::Image::thumbnail(&std::fs::read(path).unwrap(), 800).unwrap()
        });
        let mut previous = Vec::new();
        for offset in [0, 5] {
            let c = r.begin(2.0).unwrap();
            c.clear(0xffffffff);
            for row in 0..8 {
                for col in 0..40 {
                    if (col + row) % 2 == 0 {
                        c.fill_rect(
                            Rect::init((col * 8) as f32, (row * 8) as f32, 8.0, 8.0),
                            0xff242424,
                        );
                    }
                }
            }
            if let Some(image) = &photo {
                image.draw_rect(c, Rect::init(0.0, 64.0, 320.0, 72.0), 0.0, 0);
                c.fill_rect(Rect::init(160.0, 64.0, 160.0, 72.0), 0x77000000);
            }
            for line in 0..4 {
                text.paint(c, 8.0, (136 + line * 17 - offset) as f32);
            }
            let lens = Rect::init(16.0, 14.0, 122.0, 36.0);
            c.save_layer_alpha(lens, 0.5);
            assert!(!c.glass(lens, 18.0, 1.0, Glass::Lip, 0xffffffff));
            c.restore();
            let start = c.glass_stats();
            if !start.ready {
                r.end();
                return;
            }
            for y in [14.0, 82.0, 150.0] {
                for (x, profile) in [(16.0, Glass::Lip), (182.0, Glass::Convex)] {
                    assert!(c.glass(Rect { x, y, ..lens }, 18.0, 1.0, profile, 0xffffffff));
                }
            }
            // Foreground drawn after the lens stays unmodified.
            c.fill_rect(Rect::init(190.0, 166.0, 4.0, 4.0), 0xff007aff);
            assert_eq!(c.glass_stats().passes, start.passes + 6);
            assert_eq!(c.glass_stats().allocations, 1);
            r.end();
            assert_eq!(r.pixel_at(382, 335), Some(0xff007aff));
            // Compare a band, as a single scanline can land between text rows.
            let band = (316..354)
                .flat_map(|y| (100..240).step_by(4).map(move |x| (x, y)))
                .map(|(x, y)| r.pixel_at(x, y).unwrap())
                .collect::<Vec<_>>();
            assert!(band.iter().any(|&pixel| pixel != 0xffffffff));
            assert!(
                previous != band,
                "captured text must move with the scroll offset"
            );
            previous = band;
            if let Some(dir) = std::env::var_os("ZANT_COMPONENT_SNAPSHOT_DIR") {
                let path = std::path::PathBuf::from(dir).join(format!("glass-{offset}.png"));
                assert!(r.write_png(path.to_str().unwrap()));
            }
        }
    }

    #[test]
    fn moving_glass_reuses_scratch_across_frames_and_resize() {
        let mut r = Renderer::create_raster(800, 120).unwrap();
        let frame = |r: &mut Renderer, i: u32| {
            let c = r.begin(2.0).unwrap();
            c.clear(if i.is_multiple_of(2) {
                0xff000000
            } else {
                0xffffffff
            });
            let x = (i % 240) as f32;
            let lip = Rect::init(x, 14.0, 32.0, 24.0);
            let pill = Rect::init(x + 44.0, 10.0, 84.0, 32.0);
            let ready = c.glass_stats().ready;
            assert_eq!(c.glass(pill, 9.0, 1.0, Glass::Convex, 0xffffffff), ready);
            assert_eq!(c.glass(lip, 12.0, 1.0, Glass::Lip, 0xffffffff), ready);
            let stats = c.glass_stats();
            assert_eq!(stats.allocations, u32::from(ready));
            assert_eq!(stats.passes, u32::from(ready) * 2 * (i + 1));
            r.end();
            if ready {
                let center = r.pixel_at((x as usize + 16) * 2, 52).unwrap() & 255;
                assert_eq!(center > 128, i % 2 == 1);
            }
        };
        frame(&mut r, 0);
        assert!(r.resize(840, 128));
        let start = std::time::Instant::now();
        for i in 1..=240 {
            frame(&mut r, i);
        }
        eprintln!(
            "Two moving lenses, CPU at 2x: {:.3} ms/frame",
            start.elapsed().as_secs_f64() * 1000.0 / 240.0
        );
    }
}
