# Apple HIG Visual & Layout Guardrails (Cross-Platform)

## Table of Contents
1. [Copy-Pasteable Light & Dark Semantic Color Tokens](#1-copy-pasteable-light--dark-semantic-color-tokens)
2. [Concentric Geometry & Desktop Radius Presets](#2-concentric-geometry--desktop-radius-presets)
3. [Liquid Glass Layering & Scroll Edge Effect CSS](#3-liquid-glass-layering--scroll-edge-effect-css)
4. [Optical Alignment (With Dynamic Toggle Reset)](#4-optical-alignment-with-dynamic-toggle-reset)
5. [Container Routing, Hit Targets & Contrast Floors](#5-container-routing-hit-targets--contrast-floors)

---

## 0. Apple Composition & Breathing Room Scale

- **8pt Spacing Ladder**: Tightly coupled elements `8px`; inside cards/control groups `12–16px`; between major sections `24–32px`; outer canvas padding `>= 24px` (prefer generous breathing room over dense grids).
- **Type Discipline (`<= 3` sizes per view)**: Establish >= `1.5x` contrast between title and body (`Bold`/`Semibold`); cap reading prose at `55–70ch`.
- **Single Focal Hierarchy**: Keep **1** primary content focus, **1** floating control bar, and **1** solid Accent CTA per screen; recede everything else to neutral semantic surfaces.
- **Command Palette (`⌘K` / `Ctrl+K`)**: Cap height at `max-height: min(400px, 60vh)` with `overflow-y: auto` (6–8 visible rows); style the active selected row with solid Accent (`#007AFF` / `#0A84FF`) + pure `#FFFFFF` text (macOS Spotlight standard).
- **Dark Tinted Buttons**: Use `rgba(10, 132, 255, 0.26)` background with `#409CFF` or `#FFFFFF` icons (`>= 3:1` contrast) so secondary `+`/action buttons never disappear in Dark Mode.

---

## 1. Copy-Pasteable Light & Dark Semantic Color Tokens

Declare these `:root` tokens first. Never invent raw `#000`/`#333` or `bg-gray-900` dark surfaces. Always sync `color-scheme` with `[data-theme]` so native scrollbars and `light-dark()` never desync.

```css
:root, [data-theme="light"] {
  color-scheme: light;
  --surface-base: #F5F5F7;           /* Receding app canvas / grouped bg */
  --surface-elevated: #FFFFFF;       /* Primary content cards / editor */
  --surface-overlay: rgba(255, 255, 255, 0.92);
  --glass-bg: rgba(246, 246, 248, 0.78);
  --glass-border: rgba(0, 0, 0, 0.08);
  --border-hairline: rgba(0, 0, 0, 0.08);
  --highlight-inset: inset 0 1px 0 rgba(255, 255, 255, 0.65);

  /* 4-tier semantic label opacity (1 / 0.60 / 0.30 / 0.18) */
  --label-primary: rgba(0, 0, 0, 0.88);
  --label-secondary: rgba(0, 0, 0, 0.60);
  --label-tertiary: rgba(0, 0, 0, 0.30);
  --label-quaternary: rgba(0, 0, 0, 0.18);

  --accent: #007AFF;
  --accent-muted: rgba(0, 122, 255, 0.14);
  --inactive-selection: rgba(0, 0, 0, 0.08);
  --destructive: #FF3B30;
}

[data-theme="dark"] {
  color-scheme: dark;
  --surface-base: #1C1C1E;           /* Receding Base (darker, NOT #000) */
  --surface-elevated: #2C2C2E;       /* Floating Elevated (lighter for depth) */
  --surface-overlay: rgba(44, 44, 46, 0.94);
  --glass-bg: rgba(32, 32, 36, 0.76);
  --glass-border: rgba(255, 255, 255, 0.12);
  --border-hairline: rgba(255, 255, 255, 0.10);
  --highlight-inset: inset 0 1px 0 rgba(255, 255, 255, 0.14);

  --label-primary: rgba(255, 255, 255, 0.92);
  --label-secondary: rgba(255, 255, 255, 0.60);
  --label-tertiary: rgba(255, 255, 255, 0.30);
  --label-quaternary: rgba(255, 255, 255, 0.18);

  --accent: #0A84FF;
  --accent-muted: rgba(10, 132, 255, 0.22);
  --inactive-selection: rgba(255, 255, 255, 0.12);
  --destructive: #FF453A;
}
```

---

## 2. Concentric Geometry & Desktop Radius Presets

- **Concentric Corner Formula (WWDC25-356)**:
  `R_inner = max(0, R_outer - padding)` → CSS: `--r-inner: max(0px, calc(var(--r-outer) - var(--padding)));`
- **Desktop Radius Benchmarks** (avoid applying mobile `rounded-full` pills to dense desktop lists):
  - **Popover / Command Palette**: outer `12–14px`, padding `6px` → inner menu items **`6–8px`**.
  - **Sidebar selected row**: **`6–8px`** (aligned inside sidebar padding).
  - **Content card**: outer `14–16px`, padding `6–8px` → nested sub-element **`8px`**.
  - **macOS 26/27 Capsule Control Geometry**: `Button` (`~24–32px` height), `Segmented` active pill, and floating `Tabs` pill bars (`~34px` height) use full **`Capsule` (`border-radius: 9999px`)**; `Switch` (`~54×24px` track) and `Slider` thumbs use **horizontal wide-pill capsules (`~1.35:1–1.45:1`)** rather than hard-stroked `1:1` circles.
  - **Floating Glass Container Radius Ladder**: Open `Dropdown / Menu` **`14px`** (with concentric full-capsule Accent selected row), `Modal / Sheet` **`19–24px`**, large glass panels **`36px`**.

---

## 3. Liquid Glass Layering & Scroll Edge Effect CSS

- **Floating Chrome Only**: Apply frosted translucency strictly to floating navigation and control chrome (Sidebars, Toolbars, Floating Tab Bars, Popovers, Command Palettes). **Never** apply glass blur or interactive shimmer to content cards, tables, editors, or reading panes.
- **Scroll Edge Effect (Replace Hard Dividers)**:
  ```css
  .apple-scroll-edge {
    mask-image: linear-gradient(to bottom, transparent 0px, black 16px, black calc(100% - 16px), transparent 100%);
    -webkit-mask-image: linear-gradient(to bottom, transparent 0px, black 16px, black calc(100% - 16px), transparent 100%);
  }
  ```

---

## 4. Optical Alignment (With Dynamic Toggle Reset)

- **Asymmetric glyphs inside circles/squares** (play `▶`, send arrow): offset **+5%–8%** along visual mass (`transform: translateX(0.06em)`).
- **Dynamic Toggle Reset**: When an asymmetric icon toggles to a symmetric icon (e.g., `▶` → `⏸`), **reset the offset back to `transform: none`** so the symmetric icon does not lean right.
- **Icon + text pairing**: align vertically to **Cap Height** center (Web often needs `translateY(-0.5px ~ -1px)`); inside compact `24–34px` capsules on Windows ClearType, apply `<= 0.5px` baseline optical nudge for CJK/mixed labels; match icon stroke weight to adjacent font weight.
- **Unified Icon Visual Weight**: Never mix heavy solid icons on one side of a toolbar with thin `1px` outline icons on the other; match stroke weight (`1.8–2px` for outline icons beside filled glyphs).
- **Direct Manipulation Over SaaS Drag Handles**: Never place 6-dot `⋮⋮` drag handles inside floating Apple pills/toolbars (make blank pill area directly draggable; reserve a single horizontal Grabber bar strictly for non-modal Sheets).
- **Anti-Jitter Numbers**: apply `font-variant-numeric: tabular-nums` (SwiftUI `.monospacedDigit()`) to all animated counters, timers, and metrics.

---

## 5. Container Routing, Hit Targets & Contrast Floors

- **Quantity Ceilings**: Mobile Tab Bar **3–5** destinations; Desktop collapsible Sidebar with clear groups; Toolbar **max 3 groups** (never mix adjacent text and icon buttons); **max 1** accent-filled primary CTA per view.
- **Container Routing**: Drill-down/reading → push transition or master-detail Split View; short create/edit → interruptible `Sheet`/Dialog; wide-screen contextual actions → `Popover` (**max 1** open; never stack; degrade to `Sheet` on narrow screens); single-select → in-place `Menu`; reversible edits → immediate + **Undo Toast**; irreversible high-cost actions → Confirmation Dialog.
- **Hit Targets**: Desktop pointer **28 × 28 px** min (`32–36px` comfortable, floor `20px`); Touch **44 × 44 px** default (floor `28px`); visionOS **60 × 60 pt**.
- **Contrast Floors**: `<= 17px` text **`>= 4.5:1`**; `>= 18px`/bold & controls **`>= 3:1`**; target **`7:1`** for custom colors and small text across Light, Dark, and High Contrast modes.
