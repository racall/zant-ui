---
name: apple-design-and-animation
description: Guide AI coding agents (Claude Code, Codex, Cursor) to recreate authentic Apple-quality UI design, fluid spring animations, optical Liquid Glass, and micro-interactions across cross-platform Web, React, Tauri/Electron desktop apps (macOS and Windows), and mobile apps. Use whenever building, refactoring, or auditing web interfaces, desktop software, or UI animations that should look and feel like Apple.
---

# Apple Design and Animation (Cross-Platform v6.4)

Executable, zero-ambiguity UI craft and motion kit distilled from Apple HIG (through macOS 26 / iOS 26 Liquid Glass) and WWDC motion sessions (`WWDC18-803`, `WWDC23-10158`, `WWDC24-10145`, `WWDC25-323`, `WWDC25-356`). Built so **any AI agent selects and assembles verified assets instead of re-deriving physics or optics from memory**.

## Ready-to-Use Assets & Scripts (Import or Inline Verbatim — Do NOT Rewrite)
- [`assets/apple-tokens.css`](assets/apple-tokens.css): Light/Dark semantic tokens (`color-scheme` synced), 4 precomputed CSS `linear()` springs + settling durations, 3-layer Liquid Glass classes (`.lg-content { background: transparent !important }`, translucent `.lg-active-pill`), Scroll Edge Effect, and unified Reduce Motion / Transparency blocks.
- [`assets/spring.js`](assets/spring.js): Tested sub-stepped `createSpring({ response, dampingFraction })`, `APPLE_SPRINGS`, `project()`, `rubberBand()`, `releaseVelocityDecay()`, `liquidStretch()`, plus 4 drag-ready binders: **`bindLiquidSlider`**, **`bindLiquidSegmented`**, **`bindLiquidTabBar`**, and **`bindLiquidSwitch`**.
- [`assets/liquid-glass.js`](assets/liquid-glass.js): Tested `shouldUseOpticalRefraction()` gate + `attachLiquidGlass()` (`blur()` BEFORE `url(#id)`, 1:1 rim precision + `2px` taper, pill `scale 20–28`, `lastKey` theme cache, `140ms` debounced `ResizeObserver`, `--lg-hx/--lg-hy` sheen, live Reduce Transparency listener).
- [`scripts/audit-apple-ui.mjs`](scripts/audit-apple-ui.mjs): Run `node scripts/audit-apple-ui.mjs <file>` before finishing to catch plastic-UI bans and SVG optical bugs automatically.

Load supporting references on demand (one level deep):
- [Animation & Motion Recipes](references/animation-recipes.md): `motion/react` presets, Vanilla FLIP template, and SwiftUI parity.
- [Desktop & Web Guide (Tauri / React / macOS / Windows)](references/desktop-web-tauri.md): Native OS shell metrics, low-DPI hairlines, zero-reflow Sidebar + Split View, Focus Trap/Restore, Undo Toast, and cross-OS typography.
- [Apple HIG Visual & Layout Guardrails](references/hig-guardrails.md): 8pt composition scale, concentric radii, Command Palette sizing & Spotlight highlight, icon weight parity, and contrast floors.
- [Optical Liquid Glass Reference](references/liquid-glass-optics.md): 3-role parameter table, 4-way cross-platform engine router, and 3-backdrop visual verification gate.

## Zero-Ambiguity 3-Step Execution Protocol

### Step 1 · Load Verified Tokens & Engines First
Before writing any component, **import or inline `assets/apple-tokens.css`** (and `assets/spring.js` / `assets/liquid-glass.js` as needed). Never hand-write unverified spring integrators or raw dark-mode grays.

### Step 2 · Route Components by Role (No Improvisation)
- **Motion Routing**:
  - **Discrete state transitions** (buttons, switches, popovers, badges) -> precomputed CSS `linear()` tokens from `apple-tokens.css` (pair each curve verbatim with its settling duration `237 / 458 / 597 / 745ms`; keep controls interactive during the final 5% tail). Perceptual durations (`visualDuration` / `cubic-bezier`) stay `<= 450ms` (ceiling `600ms`, exits ~20% faster).
  - **Continuous gestures / rapid mid-flight retargeting** (sheets, PiP throws, rapid-click segmented pills, drag) -> `motion/react` springs or `assets/spring.js` (`createSpring` + `decayReleaseVelocity` + `project` + `rubberBand`).
  - **Zero-Jank 60/120fps Rule**: Prewarm optical maps/shaders off the hot path (`attachMorphingLens` auto-prewarms via `requestIdleCallback`); **never call `lens.destroy()` on `pointerup`/`onRest`** (use `setActive(false)`), never toggle `backdrop-filter` mid-flight inside `onUpdate`, and never mutate expensive full-screen `style.filter` underneath active Liquid Glass per frame.
  - **Desktop default**: **90% of desktop UI uses `bounce = 0`**; `bouncy` (`745ms`) is strictly for rare emotional delight (favorite/badge). Animate GPU properties only (`transform`, `opacity`, `clip-path`). Desktop press scale `0.98`, touch `0.96`.
- **Optical Refraction Boolean Gate**:
  `enableRefraction = isFloatingPrimaryChrome && hasRichBackdropUnderneath && isChromium && !reducedTransparency`
  - **TRUE (1–2 primary hero capsules per screen)**: attach `assets/liquid-glass.js` to `.lg-refract-shell` inside `.lg-root` (`.lg-content` stays `background: transparent`, `.lg-active-pill` stays translucent; `chroma: 0` over text/code/lists, `2–4` only on `Clear` colorful media `<= 120k px²`).
  - **TRANSIENT INTERACTIVE (`Morphing Lens` — Tab Bar, Segmented, Switch, Slider)**: restrained at rest, but **MUST lift into a crystal-clear (`blur: 0`, `17%` rim) draggable Liquid Glass lens during press/drag/toggle** using `attachMorphingLens(el, { preset })` + `bindLiquidSlider` / `bindLiquidSegmented` / `bindLiquidTabBar` / `bindLiquidSwitch`. **DOM rules**: mount lens as a **sibling on top (`pointer-events: none`)** (never nested inside a `backdrop-filter` ancestor), set **`overflow: visible`** on parent controls so the lifted lens swells `+4–5px` past the bar, and overlay a custom `.apple-slider-thumb` over an `opacity: 0` native `<input type="range">`.
  - **FALSE (static forms, settings rows, dialogs, content cards, large Sidebars / `⌘K`)**: zero SVG refraction — use diagonal Fresnel specular rim (`130deg`, middle `30–65%` faded to `0`), concentric radii (`--r-inner: max(0px, calc(var(--r-outer) - var(--padding)))`), and spring physics.
- **Composition & Cross-OS Polish**:
  - **macOS 26/27 Capsule Geometry & 6-State Discipline**: Use full `Capsule` (`9999px`) on Buttons, Segmented, and floating Tab pills, plus **horizontal wide-pill thumbs (`~1.4:1`, never hard-stroked circles)** on Switch & Slider; follow concentric container radii (`14px` Menu, `19–24px` Sheet/Modal, `36px` large glass panels). Keep Dark glass darkened & chroma-rich (zero grey fog) with a directional `0.75–1px` top-left/bottom-right diagonal Rim; enforce **6 states** (`Rest` zero offscreen lens, `Hover` light wash/rim only, `Pressed` `0.96–0.98` micro-scale, `Dragging` transient `Morphing Lens`, `Focused` `3px :focus-visible` contour ring, `Disabled` `55%` opacity with zero refraction/specular).
  - Enforce **8pt spacing scale** (`8 / 12–16 / 24–32px`), **`<= 3` font sizes per screen**, **Single Focal Hierarchy** (max **1** solid Accent CTA per view), `tabular-nums` on animated metrics, unified icon visual weight (`1.8–2px` stroke beside filled glyphs), and `max-height: min(400px, 60vh)` + solid `#007AFF`/`#0A84FF` white-text active row on `⌘K` Command Palettes.
  - **OS Shell vs Apple Interior**: Obey host OS for macOS vs Windows 11 window chrome, shortcuts (`⌘` vs `Ctrl` detected dynamically), desktop dialog button order, ClearType vs `antialiased`, and inactive window dimming. Never clone live production DOM trees to fake Safari SVG refraction.

### Step 3 · Automated Audit & 3-Backdrop Visual Gate
1. Run **`node scripts/audit-apple-ui.mjs <generated-file>`** — must print `PASS` (0 banned tokens: `transition-all`, `ease-in-out`, `animate-bounce`, `hover:scale-105`, `hover:-translate-y-1`, indigo-purple gradients, `shadow-lg/xl`, `bg-gray-900/slate-900`, reversed `url() blur()`, global `transform: none !important`, missing `sRGB` / `filterUnits`, 6-dot `⋮⋮` drag handles, or desaturated slate-blue primary circles in Dark glass).
2. Verify optical glass across **3 backdrops**: **checkerboard/stripes** (zero center drift, smooth rim bend), **bright+dark photo** (translucent bleed, crisp `#F5F5F7` icons), and **B&W scrolling text** (`chroma: 0`, contrast `>= 4.5:1` text / `>= 3:1` icons).
