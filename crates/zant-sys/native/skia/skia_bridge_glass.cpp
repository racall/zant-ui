// Liquid Glass. All shader coordinates are physical pixels relative to the
// copied region. The foreground (labels, focus ring) is painted afterwards.
#include "skia_bridge_internal.h"

#include "include/core/SkImage.h"
#include "include/core/SkPaint.h"
#include "include/core/SkRRect.h"
#include "include/core/SkShader.h"
#include "include/effects/SkRuntimeEffect.h"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdlib>
#include <utility>

namespace {
constexpr char kGlass[] = R"SKSL(
uniform shader backdrop;
uniform float2 center;
uniform float2 extent;
uniform float2 limit;
uniform float radius;
uniform float lift;
uniform float lip;
uniform float frost;
uniform float3 solid;

half4 sampleAt(float2 p) {
    // Never sample stale texels from a larger previous capture.
    return backdrop.eval(clamp(p, float2(0.5), limit - 0.5));
}

half4 main(float2 p) {
    float2 v = p - center;
    float2 q = abs(v) - extent + radius;
    float2 corner = max(q, float2(0));
    float len = length(corner);
    float depth = radius - len - min(max(q.x, q.y), 0.0);
    float2 n = len > 0.0001 ? corner / max(len, 0.0001)
                             : (q.x > q.y ? float2(1,0) : float2(0,1));
    n *= sign(v);

    float rim = max(1.0, 0.34 * min(extent.x, extent.y));
    float t = clamp(depth / rim, 0.0, 1.0);
    // Convex outer bevel. The lip reverses slope on the inner shoulder.
    float slope = 2.8 * (1.0 - smoothstep(0.0, 1.0, t));
    slope *= 1.0 - lip * 2.8 * smoothstep(0.12, 0.72, t);
    // Snell, air -> glass (IOR 1.5). sin(i-r) / cos(i-r) gives lateral
    // displacement per unit thickness. A flat center has exactly zero drift.
    float ci = inversesqrt(1.0 + slope * slope);
    float si = slope * ci;
    float sr = si / 1.5;
    float cr = sqrt(1.0 - sr * sr);
    float bend = (si * cr - ci * sr) / (ci * cr + si * sr);
    float2 uv = p - n * (rim * 1.6 * bend * lift);
    half4 c = sampleAt(uv);
    if (frost > 0.0) {
        float2 d = float2(frost, 0);
        c = (c * 4.0 + sampleAt(uv+d) + sampleAt(uv-d)
                     + sampleAt(uv+d.yx) + sampleAt(uv-d.yx)) * 0.125;
    }
    float grazing = 1.0 - ci;
    float f2 = grazing * grazing;
    float fresnel = 0.04 + 0.96 * f2 * f2 * grazing;
    float light = dot(n, float2(-0.6,-0.8));
    float edge = 1.0 - smoothstep(0.0, 1.25, depth);
    float shine = (fresnel + 0.32 * edge) * light * light * (1.0-t);
    half4 tint = half4(solid, 1.0);
    half4 glass = mix(c, tint, frost > 0.0 ? 0.34 : 0.19);
    glass = mix(glass, half4(1), shine);
    glass.rgb *= 1.0 - edge * (0.12 - 0.09 * light);
    return mix(tint, glass, lift);
}
)SKSL";

// Function-local static initialization is synchronized, including failure.
// No renderer/context resources are shared by different windows.
SkRuntimeEffect *prewarm() {
    static const auto result = SkRuntimeEffect::MakeForShader(SkString(kGlass));
    return result.effect.get();
}

bool flag(const char *key) {
    const char *value = std::getenv(key);
    return value && value[0] == '1' && value[1] == 0;
}

using Pair = std::array<float, 2>;

sk_sp<SkImage> capture(ZantCanvas &ctx, SkSurface &src, const SkIRect &region) {
    auto &scratch = ctx.scratch;
    const int w = region.width(), h = region.height();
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
    src.draw(dst, -region.x(), -region.y(), &copy);
    // The shader and borrowed image die before the next scratch write.
    return scratch->makeTemporaryImage();
}
}  // namespace

ZantCanvas::ZantCanvas() {
    if (!flag("ZANT_NO_MOTION") && !flag("ZANT_REDUCE_TRANSPARENCY") &&
        !zant_platform::reduce_transparency()) {
        glass = prewarm();
    }
    stats.ready = glass != nullptr;
}

extern "C" ZantGlassStats zant_canvas_glass_stats(const ZantCanvas *ctx) {
    return ctx ? ctx->stats : ZantGlassStats{};
}

extern "C" bool zant_canvas_glass(ZantCanvas *ctx, ZantRect b, float radius, float lift,
                                  bool lip, float frost, uint32_t solid) {
    if (!(lift > 0.001f) || !ctx || !ctx->glass || !ctx->canvas || ctx->layer_depth ||
        !std::isfinite(frost)) return false;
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
    frost = std::clamp(frost, 0.f, 5.f) * scale;
    // Bound both signs of refraction, frost taps and bilinear filtering.
    float pad = std::max(2.f, halfSide * 0.55f) + frost + 1.f;
    auto region = rect.makeOutset(pad, pad).roundOut();
    if (!region.intersect(SkIRect::MakeWH(src->width(), src->height()))) return false;
    auto image = capture(*ctx, *src, region);
    if (!image) return false;
    auto child = image->makeShader(SkSamplingOptions(SkFilterMode::kLinear));
    if (!child) return false;

    rect.offset(-region.x(), -region.y());
    SkRuntimeShaderBuilder builder(sk_ref_sp(ctx->glass));
    builder.child("backdrop") = std::move(child);
    builder.uniform("center") = Pair{rect.centerX(), rect.centerY()};
    builder.uniform("extent") = Pair{rect.width() * .5f, rect.height() * .5f};
    builder.uniform("limit") = Pair{float(region.width()), float(region.height())};
    builder.uniform("radius") = radius;
    builder.uniform("lift") = std::min(lift, 1.f);
    builder.uniform("lip") = lip ? 1.f : 0.f;
    builder.uniform("frost") = frost;
    builder.uniform("solid") = std::array<float, 3>{
        SkColorGetR(solid)/255.f, SkColorGetG(solid)/255.f, SkColorGetB(solid)/255.f};
    auto shader = builder.makeShader();
    if (!shader) return false;

    SkPaint paint;
    paint.setAntiAlias(true);
    paint.setShader(std::move(shader));
    paint.setBlendMode(SkBlendMode::kSrc);
    SkAutoCanvasRestore restore(canvas, true);
    canvas->resetMatrix();
    canvas->translate(region.x(), region.y());
    canvas->drawRoundRect(rect, radius, radius, paint);
    ++ctx->stats.passes;
    return true;
}
