# Desktop & Web Implementation Guide (Tauri, React, Electron, macOS & Windows)

## Table of Contents
1. [OS Shell vs. Apple Interior (macOS vs Windows 11)](#1-os-shell-vs-apple-interior-macos-vs-windows-11)
2. [Zero-Reflow Sidebar Collapse & Split View Drag](#2-zero-reflow-sidebar-collapse--split-view-drag)
3. [Translucent Chrome, WebView2 Limits & Theme Sync](#3-translucent-chrome-webview2-limits--theme-sync)
4. [Pointer, Keyboard, Focus Loop & Undo Toast](#4-pointer-keyboard-focus-loop--undo-toast)
5. [Cross-OS Typography, CJK Fallbacks & Scrollbars](#5-cross-os-typography-cjk-fallbacks--scrollbars)

---

## 1. OS Shell vs. Apple Interior (macOS vs Windows 11)

Enforce a clean boundary: **outer window shell obeys the host OS; interior layout, springs, and visual hierarchy stay 100% Apple Craft.**

| Shell Property | macOS | Windows 11 | Notes |
| :--- | :--- | :--- | :--- |
| **Titlebar Height** | `52px` unified toolbar (`38px` compact) | `36–40px` | Mark blank space `data-tauri-drag-region` / `-webkit-app-region: drag`; mark interactive children `no-drag` |
| **Window Controls** | Left native traffic lights (reserve `~76px` left padding) | Right-aligned `46 × 32px` min/max/close buttons (`#C42B1C` white text on close hover) | **Never** fake macOS traffic lights on Windows |
| **Outer Window Radius** | `16px` (larger on macOS 26 toolbar windows) | `8px` (`0px` when maximized) | Never wrap Windows apps in 24px mobile-style corners |
| **Dialog Button Order** | `[Cancel] [Confirm]` | `[Confirm] [Cancel]` (Tauri/Electron desktop) | Standard browser Web apps keep `[Secondary/Cancel] [Primary]` |
| **Shortcut Labels** | `⌘K`, `⌘Z`, `⌘,` | `Ctrl+K`, `Ctrl+Z`, `Ctrl+,` | Detect platform dynamically; always support `Esc` |
| **Inactive Window State** | Dim selected Accent fills to neutral gray; mute traffic lights | Dim selected Accent fills to neutral gray; mute caption icons | Listen to `window` `blur`/`focus` events |
| **Hairline Contrast (DPI)** | `rgba(0,0,0,0.08)` light / `rgba(255,255,255,0.10)` dark (Retina) | Lift to `rgba(0,0,0,0.10)` light / `rgba(255,255,255,0.13)` dark | Prevents washed-out borders on 100%/125% non-Retina Windows screens |

---

## 2. Zero-Reflow Sidebar Collapse & Split View Drag

Animating raw `width` causes text wrapping jitter. Use a **locked inner width + Split View pointer capture** pattern:
- **Sidebar Inner Lock**: Set the inner sidebar content to `min-width: var(--sidebar-w); width: var(--sidebar-w);` inside an outer shell with `overflow: hidden`. Collapse by translating/clipping or smoothly transitioning the shell while keeping inner content width locked so icons and labels **never wrap**.
- **Split View Divider**: Render a crisp `1px` visual hairline inside a **`6–8px` invisible hit target** (`cursor: col-resize`).
- **Pointer Capture**: Call `divider.setPointerCapture(e.pointerId)` on `pointerdown` so fast drags never lose focus, clamp width (`200px–340px`), and write the updated width back to `--sidebar-w` so subsequent collapse/expand stays synchronized.

---

## 3. Translucent Chrome, WebView2 Limits & Theme Sync

- **Layering Rule**: Apply translucent glass/vibrancy ONLY to the **Sidebar, Floating Toolbar, Popover, and Command Palette** — keep the main document/content canvas crisp, opaque, and high-contrast.
- **Windows WebView2 Performance Rule**: Never run `backdrop-filter: blur(20px)` on large animating containers in Windows WebView2. Prefer native `window-vibrancy` (Mica/Acrylic); when using CSS fallback on Windows, cap at `blur(12px)` on small, stationary chrome only.
- **Manual Theme Switching Pitfall**: Never rely on bare `light-dark(...)` without syncing `color-scheme`. Always pair explicit `[data-theme="light"]` / `[data-theme="dark"]` CSS variables with `color-scheme: light` / `color-scheme: dark` on `:root` so scrollbars, form controls, and `light-dark()` stay in sync.
- **Native + Web Layered Strategy (Tauri)**: Where native vibrancy (`window-vibrancy` / macOS `NSVisualEffectView`, Windows Mica/Acrylic) is enabled, keep the sidebar background semi-transparent; otherwise use the CSS glass tokens in `references/hig-guardrails.md`. Always honor `@media (prefers-reduced-transparency: reduce)`.

---

## 4. Pointer, Keyboard, Focus Loop & Undo Toast

- **Hover & Press**: Hover tint fill (`100–140ms`, 4–6% opacity light / 7–10% dark) — no `hover:scale-105`. Press scale converges to **`0.98`**.
- **Popovers & Menus**: Set `transform-origin` to exact trigger anchor, animate `scale(0.95 -> 1)` + opacity (`visualDuration: 0.22, bounce: 0.05`), exit ~20% faster (`150ms`), and enforce **strict mutual exclusion** (max 1 open).
- **Focus Trap & Focus Restore**: Trap `Tab` focus inside open Modals / Command Palettes; when closed via `Esc` or backdrop click, **restore focus to the trigger element**.
- **Command Palette (`⌘K` / `Ctrl+K`)**: Upper-third modal, backdrop dim (`180ms`), panel `scale(0.97 -> 1)` (`visualDuration: 0.26, bounce: 0`). Arrow-key (`↑↓`) selection must update in **`0ms` instantly** with `el.scrollIntoView({ block: "nearest" })`.
- **Keyboard Focus Rings**: Always render `:focus-visible` (`2px solid var(--accent)`, `2px` offset, inheriting concentric radius).
- **Undo Toast & Input Safety**:
  - Execute reversible actions (archive, delete to trash) immediately without confirmation modals; show a bottom-center **Undo Toast** (`4–5s` auto-dismiss, pause timer on hover, `translateX(-50%)` preserved under Reduce Motion).
  - Global `⌘Z` / `Ctrl+Z` listeners **must ignore events when focus is inside `<input>`, `<textarea>`, or `[contenteditable]`** so native text undo is never hijacked.
- **Anti-Flicker Loading Delay**: Do not render a loading spinner for async operations completing in **`< 150ms`**.

---

## 5. Cross-OS Typography, CJK Fallbacks & Scrollbars

- **System-Native Font Stack (with CJK fallbacks)**:
  ```css
  font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", "SF Pro Display",
               "PingFang SC", "Segoe UI Variable", "Segoe UI", "Microsoft YaHei UI",
               system-ui, sans-serif;
  ```
- **Font Smoothing by OS**: Apply `-webkit-font-smoothing: antialiased` on **macOS only**; leave default subpixel ClearType rendering on **Windows** so 13–14px UI text never looks thin or blurry.
- **Desktop Base Sizes**: `13–14px` for dense desktop UI chrome (sidebars, toolbars, tables), `15–16px` for comfortable reading. Never use `Ultralight`/`Thin`/`Light`.
- **Scrollbars & Overscroll**: Use `scrollbar-width: thin` and `overscroll-behavior: contain` inside scrollable sidebars/panes so wheel momentum stays contained.
