# Optical Liquid Glass Reference (Web / Tauri / Cross-Browser)

> **Executable Source of Truth**: Import or inline [`../assets/apple-tokens.css`](../assets/apple-tokens.css) and [`../assets/liquid-glass.js`](../assets/liquid-glass.js) directly instead of rewriting Snell SDF maps or CSS rims from memory.

## Table of Contents
1. [Single Source of Truth Parameter Table (3 Glass Roles)](#1-single-source-of-truth-parameter-table-3-glass-roles)
2. [Boolean Refraction Gate & 3-Layer Non-Clipping DOM](#2-boolean-refraction-gate--3-layer-non-clipping-dom)
3. [Honest 4-Way Cross-Platform Engine Router (No Production DOM Cloning)](#3-honest-4-way-cross-platform-engine-router-no-production-dom-cloning)
4. [Mandatory 3-Backdrop Visual Verification Gate](#4-mandatory-3-backdrop-visual-verification-gate)
5. [Interactive Morphing Lens Blueprint](#5-interactive-morphing-lens-blueprint-verified-against-x--github-open-source-benchmarks)
6. [7-Component × 6-State Optical Matrix (macOS 26/27 Verified)](#6-7-component--6-state-optical-matrix-macos-2627-verified)

---

## 1. Single Source of Truth Parameter Table (3 Glass Roles)

Always apply **`blur()` BEFORE `url(#id)`** so Gaussian blur does not smear away curved Snell edge refraction.

| Glass Role | Target Use | Optical Filter Order | `scale` / `chroma` | Tint & Contrast |
| :--- | :--- | :--- | :--- | :--- |
| **1. Floating Glass Panel** | Floating Sidebars (`6–8px` outer margin + concentric radius), Command Palettes, long Popovers | `blur(12–16px) saturate(180%)` (Win WebView2 `<= 12px`; **no `feDisplacementMap`**) | None (keep `130deg` diagonal Fresnel rim, zeroed `30–65%` middle) | Light `rgba(246,246,248,0.72)` / Dark `rgba(28,30,36,0.68)` |
| **2. Liquid Glass `Regular`** | Floating Pill Toolbars, Tab Bars, Segmented Chrome, MiniPlayers (`<= 120k px²`) | **`blur(3–5px) saturate(175%) [brightness(0.84)] url(#id)`** | `scale: 20–28` (`h <= 64px`) / `24–32` (larger), `2px` outer taper; **`chroma: 0` over text/code/lists** | Light `0.22–0.34` (`0.5px` dark outer edge) / Dark `0.34–0.46` |
| **3. Liquid Glass `Clear`** | Hero lenses & media controls over photos/video ONLY (`<= 120k px²`, `<= 2` on screen) | **`blur(2–3px) saturate(180%) [brightness(0.86)] url(#id)`** | `scale: 24–32`; optional **`chroma: 2–4`** (`R=S+C, G=S, B=S-C`) over colorful media only | Light `0.14–0.24` / Dark `0.28–0.38` |
| **4. `Morphing Lens` (Transient)** | Tab Bar / Segmented sliders, Switch knobs, Slider thumbs **ONLY during press/drag/toggle** (`attachMorphingLens`) | **`blur(1.5px) saturate(185–190%) url(#id)`** (auto-cleared when settled!) | `scale: 14–16`, `chroma: 0`; velocity stretch `scaleX/Y` via `liquidStretch()` | Light `0.18–0.22` / Dark `0.10–0.22` + bright rim (sits above icons/track with `pointer-events: none`) |

- **Optical Quiet Zone**: `bevel <= min(22px, height * 0.30)` and `padding >= bevel * 0.65`.
- **1+2 Glass Budget & Shared Capsule**: Max 1 primary nav glass bar + 2 transient overlays; adjacent buttons share 1 capsule.
- **No Double-Painting & Translucent Active Pill**: `.lg-content` MUST stay `background: transparent !important`. Active selection sliders inside glass (`.lg-active-pill`) stay translucent (`rgba(255,255,255,0.64)` light / `rgba(255,255,255,0.18)` dark), never opaque `0.94` gray stickers.
- **Primary Circular CTA in Dark Glass**: Media transport uses solid `#F5F5F7` + dark `#1D1D1F` icon; functional CTA uses `#0A84FF` + white icon. Never use desaturated slate-blue circles (`#35495E`) or static `35%` black sunglasses overlays (`2.44:1` WCAG fail on white).

---

## 2. Boolean Refraction Gate & 3-Layer Non-Clipping DOM

Enable SVG refraction ONLY when:
`isFloatingPrimaryChrome && hasRichBackdropUnderneath && isChromium && !reducedTransparency`

```html
<div class="lg-root" style="border-radius: 9999px;">
  <div class="lg-refract-shell" aria-hidden="true"></div>
  <div class="lg-specular-rim" aria-hidden="true"></div>
  <div class="lg-content">
    <!-- Unclipped foreground controls; use .lg-active-pill for sliding indicators -->
  </div>
</div>
```
Wire `attachLiquidGlass(root.querySelector(".lg-refract-shell"))` from `assets/liquid-glass.js` (includes `lastKey` theme cache, `140ms` debounced `ResizeObserver`, `filterUnits="userSpaceOnUse"`, `color-interpolation-filters="sRGB"`, pointer sheen `--lg-hx/--lg-hy`, and live `prefers-reduced-transparency` cleanup).

---

## 3. Honest 4-Way Cross-Platform Engine Router (No Production DOM Cloning)

> **Never clone live production DOM trees** to fake Safari SVG refraction, and **never use WebGL over live scrolling HTML DOM**.

| Host Runtime & Background | Production Strategy |
| :--- | :--- |
| **Live DOM + Chromium / Electron / Tauri Windows (WebView2)** | `assets/liquid-glass.js` (`blur(...) saturate(...) url(#id)` — stays active at 60fps during drag/scroll) |
| **Image / Video / Canvas Hero Background (All Browsers)** | Optional lightweight **WebGL2 fragment shader** (true 120fps Snell + RGB dispersion everywhere) |
| **Tauri macOS (WKWebView)** | Native `NSGlassEffectView` / `window-vibrancy` + `.lg-specular-rim` |
| **Live DOM + Safari / Firefox** | Crisp low-blur Specular Fallback (`blur(8px) saturate(185%)`) + diagonal Fresnel rim + `--lg-hx/--lg-hy` sheen |

---

## 4. Mandatory 3-Backdrop Visual Verification Gate

Inspect screenshots across **3 stress-test backdrops** before shipping:
1. **Checkerboard / B&W Stripes**: Zero center drift (`sRGB` active), smooth rim curvature (`scale 20–28`, zero top-edge vertical tearing).
2. **High-Contrast Bright + Dark Photo**: Translucent color bleed, crisp `#F5F5F7` icons (`stroke >= 1.6–2px`), no dirty sunglasses mud.
3. **Pure White & Pure Black Scrolling Text Lists**: `chroma: 0` zero red/blue ghosting, composited contrast `>= 4.5:1` text / `>= 3:1` icons.

---

## 5. Interactive Morphing Lens Blueprint (Verified Against X & GitHub Open-Source Benchmarks)

Distilled from real iOS 26 controls and top open-source web implementations (`LeonardSEO/liquid-glass-react`, `bilalgursen/liquid-glass`, `9und30/glassy-liquid`):
1. **Crystal-Clear `blur: 0` Center + Narrow `17%` Rim**: Unlike frosted panels, interactive Switch (`lift 1.42x`), Slider (`37×24px -> 58×37.5px`, `lift 1.56x`), Segmented Control (`lift 1.14x`), and Tab Bar lenses use `blur: 0`, `tint: transparent/0.08`, and `bevel = height * 0.17` so the track/text/icons underneath stay sharp and visibly **bend** around the rim.
2. **Pre-Sized Lens Box Scaled Down at Rest**: Size the lens DOM box to `(width * lift, height * lift)` and scale down by `(1 + (lift - 1) * s) / lift` at rest so `ResizeObserver` never rebuilds the SVG displacement map mid-drag.
3. **Fast Dual-Layer Crossfade**: Drive both layers from one `lifted` spring (`0..1`): solid white knob fades out fast (`opacity = clamp(1 - s * 1.8, 0, 1)`), glass specular rim fades in (`opacity = s`), and stays clear glass mid-flight until `x` settles (`|dx| < 1.5 && |vx| < 30`).
4. **Volume-Conserving Velocity Stretch**: `pull = Math.min(0.14, Math.abs(vx) / 3500) * s`; `scaleX = scale * (1 + pull)`, `scaleY = scale * (1 - pull / 2)` (never uniform stretch).
5. **Overshoot End-Stretch**: Dragging a Slider or Tab Bar past `0%` / `100%` rubberbands up to `18px` and stretches the track/bar with the lens (`left: -before; right: -after`), then springs back.
6. **No Nested `backdrop-filter` (Chromium Compositor Trap)**: Never place a `Morphing Lens` inside an ancestor that already has `backdrop-filter`, `opacity < 1`, `filter`, `mask`, or `clip-path` — Chromium truncates the backdrop and kills refraction. Always mount the lens as a **sibling on top (`pointer-events: none`)** with **`overflow: visible`** on the parent bar/segmented/switch/slider so the lifted `HeldLens` can visibly swell `+4–5px` beyond the track bounds.
7. **Slider Native Thumb Trap**: `::-webkit-slider-thumb` cannot run SVG `backdrop-filter`. Keep native `<input type="range">` at `opacity: 0` (preserving keyboard/VoiceOver a11y) and overlay a custom DOM `.apple-slider-thumb` driven by `attachMorphingLens(el, { preset: "slider" })`.
8. **Unified Draggable Lens Across All 4 Controls**: Tab Bar, Segmented Control, Switch (wide capsule `~81:51` ratio, not tiny dot), and Slider ALL support direct press-and-drag with the same `Morphing Lens` + `rubberBand` end overshoot.

---

## 6. 7-Component × 6-State Optical Matrix (macOS 26/27 Verified)

Applies uniformly across `Button`, `Switch`, `Slider`, `Segmented`, `Tabs`, `Dropdown / Menu`, and `Modal / Sheet`:

### Surface Variants & Directional Rim (Light vs. Dark)
- **Three Material Variants**: `Regular` (neutral adaptive glass), `Prominent` (accent-tinted primary CTA), and `Tinted` (semantic accent wash).
- **Large Glass Panels**: `12–18px` soft frosted core + `6–10px` curved C2 narrow rim.
  - **Light Mode**: Cool-white luminance lift + wide diffuse outer elevation shadow; **never** draw a harsh `1px` solid outline around glass.
  - **Dark Mode**: **Darkened, chroma-rich tint (zero muddy grey/white fog)** + **`0.75–1px` directional diagonal Rim** (specular peak at top-left and bottom-right corners, attenuating to `0` at top-right and bottom-left).

### 6-State Optical Rules
| State | Visual & Optical Behavior | Offscreen Refraction / Pass Budget |
| :--- | :--- | :--- |
| **Rest** | Clean capsule or concentric surface; Switch & Slider use **horizontal wide-pill solid thumbs (`~1.35:1–1.45:1`)** with zero permanent bright halo | **0** offscreen allocation on resting knobs/thumbs |
| **Hover** | Subtle bright wash + slight Rim lift only; **never** float upward (`translateY`) or plastic-scale | **0** offscreen refraction (pure stroke/gradient) |
| **Pressed** | `0.95–0.98` micro-scale (`0.96–0.97` on small glass buttons; large panels unscaled) + gentle dark wash preserving Rim specular | Transient only if entering drag |
| **Dragging / Active** | Lift into crystal-clear **`Morphing Lens`** (`blur: 0`, `17%` narrow rim; Switch `Lip` / Slider & Segmented `Convex`, volume-conserving `pull <= 0.14`, `18px` `rubberBand` end overshoot) | Active only while `lift > 0.001`; auto-clears at rest |
| **Focused** | Contour-hugging **`3px` (`3pt`) Accent outer ring**, triggered strictly via keyboard (`:focus-visible`), never on pointer click | **0** offscreen refraction |
| **Disabled** | Unified **`~55%` opacity** with **zero refraction, zero specular Rim, and zero elevation shadow** while preserving silhouette legibility | **0** offscreen refraction |
