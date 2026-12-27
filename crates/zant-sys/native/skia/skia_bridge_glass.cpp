// Liquid Glass. All shader coordinates are physical pixels relative to the
// copied region. The foreground (labels, focus ring) is painted afterwards.
#include "skia_bridge_internal.h"

#include "include/core/SkImage.h"
#include "include/core/SkColorFilter.h"
#include "include/core/SkPaint.h"
#include "include/core/SkRRect.h"
#include "include/core/SkShader.h"
#include "include/effects/SkRuntimeEffect.h"
#include "include/effects/SkImageFilters.h"
#include "include/effects/SkGradient.h"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdlib>
#include <utility>

namespace {
constexpr char kTransmission[] = R"SKSL(
uniform float saturation;
uniform float tint;
uniform float dark;
uniform float panel;
uniform float3 solid;

float3 transmit(half4 c) {
    float y = dot(c.rgb, float3(0.2126,0.7152,0.0722));
    float3 rgb = clamp(mix(float3(y), float3(c.rgb), saturation), 0.0, 1.0);
    // Never use a white resting thumb as the dark glass tint.
    rgb = mix(rgb, mix(solid, float3(0), dark), tint);
    if (panel > 0.5) {
        // Preserve chroma while limiting the brightest dark-mode backdrop.
        float energy = dot(rgb*rgb, float3(0.2126,0.7152,0.0722));
        rgb *= min(1.0, 0.39 * inversesqrt(max(energy, 0.001)));
    }
    return rgb;
}
)SKSL";

constexpr char kGlass[] = R"SKSL(
uniform shader backdrop;
uniform float2 center;
uniform float2 extent;
uniform float2 limit;
uniform float radius;
uniform float lift;
uniform float lip;
uniform float bevel;
uniform float stroke;
uniform float strength;
uniform float filtered;
uniform float halfPixel;
uniform float2 lobes;

// Quintic Hermite height profile. First and second derivatives vanish at
// both joins. max H' = 15/8; bound the amplitude, never hard-clip a slope.
float H(float x) {
    float t = clamp(x, 0.0, 1.0);
    return t*t*t*(10.0 + t*(-15.0 + 6.0*t));
}

half4 main(float2 p) {
    float2 v = p - center;
    float2 q = abs(v) - (extent - radius);
    float2 corner = max(q, float2(0));
    float len = length(corner);
    float depth = radius - len - min(max(q.x, q.y), 0.0);
    // The field is flat well before the medial axis. Project onto the
    // rounded box core; no dominant-axis branch at diagonal corners.
    float2 n = sign(v) * corner / max(len, 0.0001);
    float t = clamp(depth / bevel, 0.0, 1.0);
    float convex = 0.48 * (1.0 - H(t));
    float shoulder = 0.21 - 0.28*H(t/0.6) + 0.07*H((t-0.6)/0.4);
    // Normal derivative <= .90 (convex) or .875 (lip). Tangential
    // derivative <= .48*.65/(1-.65) since bevel <= .65*radius.
    float bend = mix(convex, shoulder, lip) * min(strength, 1.0);
    float2 uv = clamp(p - n * (bevel * bend * lift), float2(halfPixel), limit - halfPixel);
    half4 c = backdrop.eval(uv);
    float3 rgb = float3(c.rgb);
    if (filtered < 0.5) rgb = transmit(c);
    float light = dot(n, float2(-0.6,-0.8));
    float edge = 1.0 - smoothstep(stroke*0.35, stroke+0.5, depth);
    float shine = abs(light) * (light > 0.0 ? lobes.x : lobes.y);
    rgb *= 1.0 - 0.14 * edge;
    rgb = mix(rgb, float3(1), shine * (edge + 0.10*(1.0-t)*(1.0-edge)));
    return half4(mix(solid, rgb, lift), 1);
}
)SKSL";

// Function-local static initialization is synchronized, including failure.
// No renderer/context resources are shared by different windows.
SkRuntimeEffect *prewarm() {
    static const auto result = SkRuntimeEffect::MakeForShader(SkString((std::string(kTransmission)+kGlass).c_str()));
    return result.effect.get();
}

SkRuntimeEffect *transmission() {
    static const auto result = SkRuntimeEffect::MakeForColorFilter(SkString(
        (std::string(kTransmission) + "half4 main(half4 c) {return half4(transmit(c),1);}").c_str()));
    return result.effect.get();
}

void setColor(SkRuntimeEffectBuilder &builder, ZantGlassSpec spec, uint32_t solid) {
    builder.uniform("saturation") = spec.saturation;
    builder.uniform("tint") = spec.tint;
    builder.uniform("dark") = spec.dark ? 1.f : 0.f;
    builder.uniform("panel") = spec.dark && spec.blur > 0 ? 1.f : 0.f;
    builder.uniform("solid") = std::array<float, 3>{
        SkColorGetR(solid)/255.f, SkColorGetG(solid)/255.f, SkColorGetB(solid)/255.f};
}

bool flag(const char *key) {
    const char *value = std::getenv(key);
    return value && value[0] == '1' && value[1] == 0;
}

using Pair = std::array<float, 2>;

sk_sp<SkImage> capture(ZantCanvas &ctx, SkSurface &src, const SkIRect &region, float blur,
                       float pixel, sk_sp<SkColorFilter> color) {
    auto &scratch = ctx.scratch;
    const int w = std::ceil(region.width()/pixel), h = std::ceil(region.height()/pixel);
    if (!scratch || scratch->width() < w || scratch->height() < h) {
        // Bucket the growing spring envelope. Keep capacity through release.
        auto capacity = [](int n) { return (n + 63) / 64 * 64; };
        auto next = src.makeSurface(std::max(capacity(w), scratch ? scratch->width() : 0),
                                    std::max(capacity(h), scratch ? scratch->height() : 0));
        if (!next) return nullptr;
        scratch = std::move(next);
        ++ctx.stats.allocations;
    }
    // Draw directly from the texture-backed swap chain. Snapshotting an
    // externally owned render target can force a copy of the whole window.
    auto *dst = scratch->getCanvas();
    SkAutoCanvasRestore restore(dst, true);
    dst->clipRect(SkRect::MakeIWH(w, h));
    SkPaint copy;
    copy.setBlendMode(SkBlendMode::kSrc);
    if (blur > 0) {
        // Filter the source before displacement. The destination clip limits
        // filter work to the requested region plus the kernel footprint.
        dst->scale(1/pixel, 1/pixel);
        auto frost = SkImageFilters::Blur(blur, blur, SkTileMode::kClamp, nullptr);
        copy.setImageFilter(SkImageFilters::ColorFilter(std::move(color), std::move(frost)));
    }
    src.draw(dst, -region.x(), -region.y(), SkSamplingOptions(SkFilterMode::kLinear), &copy);
    // The shader and borrowed image die before the next scratch write.
    return scratch->makeTemporaryImage();
}
}  // namespace

ZantCanvas::ZantCanvas() {
    if (!flag("ZANT_NO_MOTION") && !flag("ZANT_REDUCE_TRANSPARENCY") &&
        !zant_platform::reduce_transparency()) {
        glass = prewarm();
        transmission();
    }
    stats.ready = glass != nullptr;
}

extern "C" ZantGlassStats zant_canvas_glass_stats(const ZantCanvas *ctx) {
    return ctx ? ctx->stats : ZantGlassStats{};
}

extern "C" void zant_canvas_clip_out(ZantCanvas *ctx, ZantRect r, float radius) {
    if (!ctx || !ctx->canvas) return;
    auto shape = zant_skia::make_rrect(r.x, r.y, r.width, r.height, radius);
    ctx->canvas->clipRRect(shape, SkClipOp::kDifference, true);
}

// A direct gradient stroke, no backdrop read, saveLayer or runtime effect.
extern "C" void zant_canvas_rim(ZantCanvas *ctx, ZantRect r, float radius, float width,
                                float primary, float secondary) {
    if (!ctx || !ctx->canvas || !ctx->glass || r.width <= width || r.height <= width) return;
    const SkPoint ends[] = {{r.x, r.y}, {r.x+r.width, r.y+r.height}};
    const SkColor4f colors[] = {{1,1,1,primary}, {1,1,1,0}, {1,1,1,0}, {1,1,1,secondary}};
    const float stops[] = {0,.35f,.65f,1};
    const SkGradient gradient({colors, stops, SkTileMode::kClamp}, {});
    SkPaint paint;
    paint.setShader(SkShaders::LinearGradient(ends, gradient));
    paint.setAntiAlias(true);
    paint.setStyle(SkPaint::kStroke_Style);
    paint.setStrokeWidth(width);
    const float d = width * .5f;
    ctx->canvas->drawRRect(zant_skia::make_rrect(r.x+d, r.y+d, r.width-width, r.height-width, radius-d), paint);
}

extern "C" bool zant_canvas_glass(ZantCanvas *ctx, ZantRect b, float radius, float lift,
                                  ZantGlassSpec spec, uint32_t solid) {
    if (!(lift > 0.001f) || !ctx || !ctx->glass || !ctx->canvas || ctx->layer_depth ||
        !std::isfinite(spec.blur)) return false;
    auto *canvas = ctx->canvas;
    auto *src = canvas->getSurface();
    const auto matrix = canvas->getTotalMatrix();
    if (!src || !matrix.isScaleTranslate() || !(radius > 0 && b.width > 0 && b.height > 0))
        return false;
    SkRect rect = matrix.mapRect(SkRect::MakeXYWH(b.x, b.y, b.width, b.height));
    if (!rect.isFinite() || rect.isEmpty() ||
        !rect.intersects(SkRect::Make(canvas->getDeviceClipBounds())))
        return false;
    float scale = matrix.getMinScale();
    const float halfSide = std::min(rect.width(), rect.height()) * 0.5f;
    radius = std::min(radius * scale, halfSide);
    const float bevel = std::min(spec.bevel * scale, .65f * radius);
    if (!(bevel > 0)) return false;
    float pad = std::ceil(bevel * .48f) + 1.f;
    auto region = rect.makeOutset(pad, pad).roundOut();
    if (!region.intersect(SkIRect::MakeWH(src->width(), src->height()))) return false;
    // The frosted core is band-limited. Filter and tone-map before
    // displacement; 2x2 bilinear reduction integrates all source pixels.
    const float pixel = spec.blur * scale >= 4.f ? 2.f : 1.f;
    sk_sp<SkColorFilter> color;
    if (spec.blur > 0) {
        if (!transmission()) return false;
        SkRuntimeColorFilterBuilder tone(sk_ref_sp(transmission()));
        setColor(tone, spec, solid);
        color = tone.makeColorFilter();
        if (!color) return false;
    }
    auto image = capture(*ctx, *src, region, spec.blur * scale, pixel, std::move(color));
    if (!image) return false;
    auto child = image->makeShader(SkSamplingOptions(SkFilterMode::kLinear), SkMatrix::Scale(pixel,pixel));
    if (!child) return false;

    rect.offset(-region.x(), -region.y());
    SkRuntimeShaderBuilder builder(sk_ref_sp(ctx->glass));
    builder.child("backdrop") = child;
    builder.uniform("center") = Pair{rect.centerX(), rect.centerY()};
    builder.uniform("extent") = Pair{rect.width() * .5f, rect.height() * .5f};
    builder.uniform("limit") = Pair{float(region.width()), float(region.height())};
    builder.uniform("radius") = radius;
    builder.uniform("lift") = std::min(lift, 1.f);
    builder.uniform("lip") = spec.lip ? 1.f : 0.f;
    builder.uniform("bevel") = bevel;
    builder.uniform("stroke") = spec.stroke * scale;
    builder.uniform("strength") = spec.strength;
    setColor(builder, spec, solid);
    builder.uniform("filtered") = spec.blur > 0 ? 1.f : 0.f;
    builder.uniform("halfPixel") = pixel * .5f;
    builder.uniform("lobes") = Pair{spec.primary, spec.secondary};
    auto shader = builder.makeShader();
    if (!shader) return false;

    SkPaint paint;
    paint.setAntiAlias(true);
    paint.setShader(std::move(shader));
    paint.setBlendMode(SkBlendMode::kSrc);
    SkAutoCanvasRestore restore(canvas, true);
    canvas->resetMatrix();
    canvas->translate(region.x(), region.y());
    // Where H is flat the transmitted backdrop is the exact shader
    // result. Paint that interior directly, preserving full-resolution
    // sampling and directional glints throughout the entire bevel.
    if (spec.blur > 0 && lift >= 1 && halfSide > bevel + 2) {
        auto inner = rect.makeInset(bevel+1, bevel+1);
        // The unclamped fast fill must also stay within the current
        // capture, even when only a sliver of the panel is on screen.
        const auto safe = SkRect::MakeIWH(region.width(), region.height()).makeInset(pixel, pixel);
        if (inner.intersect(safe)) {
            const float rad = std::max(0.f, radius-bevel-1);
            auto core = SkRRect::MakeRectXY(inner, rad, rad);
            SkPaint flat;
            flat.setShader(std::move(child));
            flat.setBlendMode(SkBlendMode::kSrc);
            canvas->drawRRect(core, flat);
            canvas->clipRRect(core, SkClipOp::kDifference, false);
        }
    }
    canvas->drawRoundRect(rect, radius, radius, paint);
    ++ctx->stats.passes;
    return true;
}
