// Canvas state, clipping, shapes and paths.
#include "skia_bridge_internal.h"

#include "include/core/SkBlurTypes.h"
#include "include/core/SkMaskFilter.h"
#include "include/core/SkPaint.h"
#include "include/core/SkPathBuilder.h"
#include "include/core/SkRRect.h"

#include <algorithm>
#include <cmath>

namespace zant_skia {

SkColor make_color(uint32_t argb) {
    return static_cast<SkColor>(argb);
}

SkRRect make_rrect(float x, float y, float w, float h, float radius) {
    const float r = std::max(0.0f, std::min(radius, std::min(w, h) * 0.5f));
    return SkRRect::MakeRectXY(SkRect::MakeXYWH(x, y, w, h), r, r);
}

}  // namespace zant_skia

using zant_skia::make_color;
using zant_skia::make_rrect;

namespace {

SkPaint fill_paint(uint32_t argb) {
    SkPaint paint;
    paint.setAntiAlias(true);
    paint.setColor(make_color(argb));
    paint.setStyle(SkPaint::kFill_Style);
    return paint;
}

SkPaint stroke_paint(uint32_t argb, float width) {
    SkPaint paint;
    paint.setAntiAlias(true);
    paint.setColor(make_color(argb));
    paint.setStyle(SkPaint::kStroke_Style);
    paint.setStrokeWidth(width);
    paint.setStrokeJoin(SkPaint::kRound_Join);
    paint.setStrokeCap(SkPaint::kRound_Cap);
    return paint;
}

}  // namespace

extern "C" {

void zant_canvas_save(ZantCanvas *canvas) {
    if (canvas && canvas->canvas) canvas->canvas->save();
}

void zant_canvas_restore(ZantCanvas *canvas) {
    if (!canvas || !canvas->canvas) return;
    canvas->canvas->restore();
    if (canvas->layer_depth > canvas->canvas->getSaveCount()) canvas->layer_depth = 0;
}

void zant_canvas_translate(ZantCanvas *canvas, float x, float y) {
    if (canvas && canvas->canvas) canvas->canvas->translate(x, y);
}

void zant_canvas_scale(ZantCanvas *canvas, float sx, float sy) {
    if (canvas && canvas->canvas) canvas->canvas->scale(sx, sy);
}

void zant_canvas_save_layer_alpha(ZantCanvas *canvas, float x, float y, float width, float height, float alpha) {
    if (!canvas || !canvas->canvas) return;
    SkRect bounds = SkRect::MakeXYWH(x, y, width, height);
    ++canvas->stats.layers;
    canvas->canvas->saveLayerAlphaf(&bounds, alpha);
    // getSurface() exposes the root, not an in-progress opacity layer.
    if (!canvas->layer_depth) canvas->layer_depth = canvas->canvas->getSaveCount();
}

void zant_canvas_clip_rect(ZantCanvas *canvas, float x, float y, float width, float height) {
    if (canvas && canvas->canvas) {
        canvas->canvas->clipRect(SkRect::MakeXYWH(x, y, width, height), SkClipOp::kIntersect, true);
    }
}

void zant_canvas_clear(ZantCanvas *canvas, uint32_t color) {
    if (canvas && canvas->canvas) canvas->canvas->clear(make_color(color));
}

void zant_canvas_fill_rect(ZantCanvas *canvas, float x, float y, float width, float height,
                           uint32_t color) {
    if (!canvas || !canvas->canvas) return;
    canvas->canvas->drawRect(SkRect::MakeXYWH(x, y, width, height), fill_paint(color));
}

void zant_canvas_shadow_round_rect(ZantCanvas *canvas, float x, float y, float width, float height,
                                   float radius, uint32_t color, float blur) {
    if (!canvas || !canvas->canvas || blur <= 0.0f) return;
    SkPaint paint;
    paint.setAntiAlias(true);
    paint.setColor(color);
    paint.setMaskFilter(SkMaskFilter::MakeBlur(kNormal_SkBlurStyle, blur));
    canvas->canvas->drawRRect(make_rrect(x, y, width, height, radius), paint);
}

void zant_canvas_fill_round_rect(ZantCanvas *canvas, float x, float y, float width, float height,
                                 float radius, uint32_t color) {
    if (!canvas || !canvas->canvas) return;
    canvas->canvas->drawRRect(make_rrect(x, y, width, height, radius), fill_paint(color));
}

void zant_canvas_stroke_round_rect(ZantCanvas *canvas, float x, float y, float width, float height,
                                   float radius, uint32_t color, float stroke_width) {
    if (!canvas || !canvas->canvas) return;
    // Neutral Apple separators only. Keep focus rings, animated colors and
    // transparent strokes intact. Snap in device space after translation.
    const unsigned alpha = SkColorGetA(color), rgb = color & 0xffffff;
    if (stroke_width > 0.f && stroke_width <= 1.f && (rgb == 0 || rgb == 0xffffff) &&
        alpha >= 20 && alpha <= 33) {
        auto *c = canvas->canvas;
        const auto m = c->getTotalMatrix();
        if (m.isScaleTranslate() && m.getMaxScale() < 1.5f) {
            auto r = m.mapRect(SkRect::MakeXYWH(x, y, width, height));
            auto snap = [](float v) { return std::floor(v) + 0.5f; };
            r.setLTRB(snap(r.left()), snap(r.top()), snap(r.right()), snap(r.bottom()));
            SkAutoCanvasRestore restore(c, true);
            c->resetMatrix();
            const float rad = radius * m.getMinScale();
            c->drawRoundRect(r, rad, rad, stroke_paint(SkColorSetA(color, std::max(26u, alpha)), 1.f));
            return;
        }
    }
    canvas->canvas->drawRRect(make_rrect(x, y, width, height, radius),
                              stroke_paint(color, std::max(0.5f, stroke_width)));
}

void zant_canvas_draw_line(ZantCanvas *canvas, float x0, float y0, float x1, float y1,
                           uint32_t color, float stroke_width) {
    if (!canvas || !canvas->canvas) return;
    canvas->canvas->drawLine(x0, y0, x1, y1, stroke_paint(color, std::max(0.5f, stroke_width)));
}

void zant_canvas_fill_path(ZantCanvas *canvas, const float *xy, int count, uint32_t color) {
    if (!canvas || !canvas->canvas || !xy || count < 3) return;
    SkPathBuilder builder;
    builder.moveTo(xy[0], xy[1]);
    for (int i = 1; i < count; ++i) builder.lineTo(xy[i * 2], xy[i * 2 + 1]);
    builder.close();
    SkPaint paint;
    paint.setAntiAlias(true);
    paint.setColor(make_color(color));
    canvas->canvas->drawPath(builder.detach(), paint);
}

void zant_canvas_stroke_path(ZantCanvas *canvas, const float *xy, int count, uint32_t color,
                             float stroke_width, int closed) {
    if (count < 2) return;
    const int length = closed ? -count : count;
    zant_canvas_stroke_contours(canvas, xy, count, &length, 1, color, stroke_width);
}

void zant_canvas_stroke_contours(ZantCanvas *canvas, const float *xy, size_t count,
                                 const int *lengths, size_t runs, uint32_t color, float stroke_width) {
    if (!canvas || !canvas->canvas || !xy || !lengths || !runs) return;
    SkPathBuilder builder;
    for (size_t k = 0; k < runs; ++k) {
        const int64_t length = lengths[k];
        const size_t n = static_cast<size_t>(length < 0 ? -length : length);
        if (n < 2 || n > count) return;
        builder.moveTo(xy[0], xy[1]);
        for (size_t i = 1; i < n; ++i) builder.lineTo(xy[i * 2], xy[i * 2 + 1]);
        if (length < 0) builder.close();
        xy += n * 2;
        count -= n;
    }
    SkPaint paint;
    paint.setAntiAlias(true);
    paint.setStyle(SkPaint::kStroke_Style);
    paint.setStrokeWidth(stroke_width);
    paint.setStrokeJoin(SkPaint::kRound_Join);
    paint.setStrokeCap(SkPaint::kRound_Cap);
    paint.setColor(make_color(color));
    canvas->canvas->drawPath(builder.detach(), paint);
}

}  // extern "C"
