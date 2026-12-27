# Web, React & Cross-Platform Animation Recipes

## Table of Contents
1. [Precomputed CSS `linear()` Spring Tokens](#1-precomputed-css-linear-spring-tokens)
2. [Zero-Dependency Vanilla JS `rAF` Spring Solver & Physics Helpers](#2-zero-dependency-vanilla-js-raf-spring-solver--physics-helpers)
3. [Vanilla JS Shared-Element FLIP Template](#3-vanilla-js-shared-element-flip-template)
4. [React / Motion Recipes (Web, Tauri & Electron)](#4-react--motion-recipes-web-tauri--electron)
5. [Safe Dual Accessibility CSS (No Layout-Breaking `transform: none`)](#5-safe-dual-accessibility-css-no-layout-breaking-transform-none)
6. [Native SwiftUI Parity Reference](#6-native-swiftui-parity-reference)

---

## 1. Precomputed CSS `linear()` Spring Tokens

Use these for **discrete state transitions** (buttons, switches, badges, toggles) with no gesture release velocity. They run on the compositor thread with zero JS overhead.

> **Critical**: The durations below are physical **settling durations**, NOT perceptual `visualDuration`. Always pair each curve with its exact `ms` value (do not clamp `745ms` to `600ms`).

```css
:root {
  /* Perceptual 0.35s, bounce 0 — sidebars, lists, general state */
  --spring-smooth-dur: 597ms;
  --spring-smooth: linear(0, 0.1005, 0.2916, 0.4794, 0.6333, 0.7488, 0.8314, 0.8869, 0.926, 0.952, 0.9691, 0.9802, 0.9874, 0.992, 0.9949, 0.9968, 0.998, 0.9987, 0.9992, 0.9995, 1);

  /* Perceptual 0.28s, bounce 0.15 — switches, controls */
  --spring-snappy-dur: 458ms;
  --spring-snappy: linear(0, 0.097, 0.2952, 0.4999, 0.6714, 0.7992, 0.8866, 0.9423, 0.9752, 0.993, 1.0015, 1.0046, 1.0052, 1.0045, 1.0035, 1.0024, 1.0016, 1.0009, 1.0005, 1.0003, 1);

  /* Perceptual 0.40s, bounce 0.30 — low-frequency playful delight ONLY */
  --spring-bouncy-dur: 745ms;
  --spring-bouncy: linear(0, 0.1316, 0.386, 0.6367, 0.8332, 0.9546, 1.0182, 1.042, 1.0428, 1.0334, 1.0216, 1.0116, 1.0044, 1.0004, 0.9985, 0.998, 0.9983, 0.9988, 0.9993, 0.9997, 1);

  /* Perceptual 0.20s, bounce 0.10 — button/toolbar press release */
  --spring-press-dur: 237ms;
  --spring-press: linear(0, 0.0537, 0.1789, 0.3265, 0.47, 0.5965, 0.7014, 0.7785, 0.8438, 0.8925, 0.9279, 0.953, 0.9704, 0.9821, 0.9893, 0.9944, 0.9975, 0.9993, 1.0003, 1.0007, 1);

  /* Static fallback when linear() is unavailable */
  --apple-ease-out: cubic-bezier(0.22, 1, 0.36, 1);
  --apple-ease-std: cubic-bezier(0.25, 0.1, 0.25, 1);
}
```

---

## 2. Zero-Dependency Vanilla JS `rAF` Spring Solver & Physics Helpers

Required for **continuous gestures, release-velocity inheritance, and rapid mid-flight retargeting** (sheets, PiP throws, rapid-click segmented pills). Always clamp `dt <= 0.032` so tab-backgrounding never explodes the simulation into `NaN`.

```ts
// 1. Velocity projection: snap to predicted resting point, not release point.
// r = 0.998 (free scroll, PiP throw) | r = 0.99 (pagers, drawers, sheet dismiss)
export const project = (velocityPxPerSec: number, r: 0.998 | 0.99 = 0.99) =>
  (velocityPxPerSec / 1000) * (r / (1 - r));

// 1b. Pause-decay release velocity: prevents mid-air pause-then-release from flinging a sheet/pill.
export const decayReleaseVelocity = (smoothedVel: number, msSinceLastMove: number) =>
  smoothedVel * Math.exp(-Math.max(0, msSinceLastMove - 18) / 28);

// 2. Rubberbanding overscroll resistance (UIKit classic c = 0.55, d = container dimension).
export const rubberBand = (overscroll: number, dimension: number, c = 0.55) => {
  const abs = Math.abs(overscroll);
  return Math.sign(overscroll) * (1 - 1 / ((abs * c) / dimension + 1)) * dimension;
};

// 3. Convert (response, dampingFraction) to classical (mass, stiffness, damping).
export const toSpringPhysics = (response: number, dampingFraction: number, mass = 1) => ({
  mass,
  stiffness: Math.pow((2 * Math.PI) / response, 2) * mass,
  damping: (4 * Math.PI * dampingFraction * mass) / response,
});

// 4. Interruptible rAF spring solver with initialVelocity & Reduce Motion jump()
export function createSpring({
  value = 0,
  response = 0.35,
  dampingFraction = 1,
  onUpdate,
}: {
  value?: number;
  response?: number;
  dampingFraction?: number;
  onUpdate: (v: number) => void;
}) {
  const { stiffness, damping } = toSpringPhysics(response, dampingFraction);
  let x = value, v = 0, target = value, rafId = 0, lastT = 0;

  const step = (now: number) => {
    const dt = Math.min((now - lastT) / 1000, 0.032); // Prevent tab-switch explosion
    lastT = now;
    const a = -stiffness * (x - target) - damping * v;
    v += a * dt;
    x += v * dt;
    onUpdate(x);
    if (Math.abs(target - x) < 0.05 && Math.abs(v) < 0.5) { // Pixel-scale settle avoids 20+ wasted tail frames
      x = target; v = 0; rafId = 0; onUpdate(x);
      return;
    }
    rafId = requestAnimationFrame(step);
  };

  return {
    setTarget(next: number, initialVelocity?: number) {
      target = next;
      if (initialVelocity !== undefined) v = initialVelocity;
      if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
        this.jump(next);
        return;
      }
      if (!rafId) { lastT = performance.now(); rafId = requestAnimationFrame(step); }
    },
    jump(next: number) {
      cancelAnimationFrame(rafId); rafId = 0; x = next; target = next; v = 0; onUpdate(x);
    },
    get value() { return x; },
  };
}
```

---

## 3. Vanilla JS Shared-Element FLIP Template

Always set `transform-origin: top left`, animate GPU `transform` only, and make close/exit ~20% faster (`260–300ms`). For extreme aspect-ratio changes that would stretch text, prefer `View Transitions API` or `clip-path` instead of non-uniform `scale(sx, sy)`.

```ts
export function flipExpand(sourceEl: HTMLElement, modalEl: HTMLElement, isReduced: boolean) {
  if (isReduced) {
    modalEl.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 180, easing: "ease-out" });
    return;
  }
  const first = sourceEl.getBoundingClientRect();
  const last = modalEl.getBoundingClientRect();
  const dx = first.left - last.left;
  const dy = first.top - last.top;
  const sx = first.width / last.width;
  const sy = first.height / last.height;

  modalEl.style.transformOrigin = "top left";
  modalEl.animate(
    [
      { transform: `translate(${dx}px, ${dy}px) scale(${sx}, ${sy})`, opacity: 0.7 },
      { transform: "translate(0, 0) scale(1, 1)", opacity: 1 },
    ],
    { duration: 380, easing: "cubic-bezier(0.22, 1, 0.36, 1)" }
  );
}
```

---

## 4. React / Motion Recipes (Web, Tauri & Electron)

```tsx
import { motion, useReducedMotion } from "motion/react";

export const APPLE_SPRINGS = {
  smooth:  { type: "spring" as const, visualDuration: 0.35, bounce: 0 },
  snappy:  { type: "spring" as const, visualDuration: 0.28, bounce: 0.15 },
  popover: { type: "spring" as const, visualDuration: 0.24, bounce: 0.05 },
  sheet:   { type: "spring" as const, visualDuration: 0.38, bounce: 0 },
  press:   { type: "spring" as const, visualDuration: 0.20, bounce: 0.10 },
  bouncy:  { type: "spring" as const, visualDuration: 0.40, bounce: 0.30 },
  reduced: { duration: 0.18, ease: "easeOut" as const },
};

// Interruptible Segmented Control (retargets cleanly mid-flight on rapid clicks)
export function AppleSegmentedControl({
  items, activeId, onChange,
}: {
  items: { id: string; label: string }[];
  activeId: string;
  onChange: (id: string) => void;
}) {
  const reduced = useReducedMotion();
  return (
    <div className="inline-flex p-1 rounded-full bg-black/5 dark:bg-white/10">
      {items.map((item) => (
        <button
          key={item.id}
          onClick={() => onChange(item.id)}
          className="relative px-3.5 py-1.5 text-sm font-medium rounded-full"
        >
          {activeId === item.id && (
            <motion.span
              layoutId={reduced ? undefined : "apple-seg-pill"}
              transition={reduced ? APPLE_SPRINGS.reduced : APPLE_SPRINGS.snappy}
              className="absolute inset-0 rounded-full bg-white dark:bg-white/20 shadow-xs"
            />
          )}
          <span className="relative z-10">{item.label}</span>
        </button>
      ))}
    </div>
  );
}
```

---

## 5. Safe Dual Accessibility CSS (No Layout-Breaking `transform: none`)

Never apply global `transform: none !important` — it breaks `left: 50%; transform: translateX(-50%)` centered docks/toasts and `translateX(+0.06em)` optical icon alignment. Scope motion via CSS variables and safe property lists:

```css
:root {
  --motion-press-scale: 0.98; /* 0.96–0.97 on touch */
  --motion-toast-enter-y: 12px;
}

.apple-glass-chrome {
  backdrop-filter: blur(20px) saturate(180%);
  -webkit-backdrop-filter: blur(20px) saturate(180%);
  background: var(--glass-bg);
  border: 1px solid var(--glass-border);
  transition: transform var(--spring-press-dur) var(--spring-press), opacity 180ms ease-out;
}

.apple-pressable:active {
  transform: scale(var(--motion-press-scale));
}

/* Centered toast preserves translateX(-50%) even under Reduce Motion */
.apple-toast {
  left: 50%;
  transform: translate(-50%, 0);
}
.apple-toast[data-state="closed"] {
  opacity: 0;
  transform: translate(-50%, var(--motion-toast-enter-y));
}

/* Always keep @media and manual [data-motion="reduce"] in one shared rule block so nothing drifts */
@media (prefers-reduced-motion: reduce) {
  :root {
    --motion-press-scale: 1;
    --motion-toast-enter-y: 0px;
  }
  .apple-glass-chrome, .apple-animated {
    animation-duration: 180ms !important;
    transition-property: opacity, background-color, color, border-color !important;
    transition-duration: 180ms !important;
    transition-timing-function: ease-out !important;
  }
}

@media (prefers-reduced-transparency: reduce) {
  .apple-glass-chrome {
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
    background: var(--surface-elevated);
  }
}
```

---

## 6. Native SwiftUI Parity Reference

- **Presets**: `.smooth(duration: 0.35)`, `.snappy(duration: 0.28)`, `.bouncy(duration: 0.40)`, `.interactiveSpring(duration: 0.15, extraBounce: 0, blendDuration: 0.25)`.
- **Spatial zoom**: `.matchedTransitionSource(id: item.id, in: ns)` + `.navigationTransition(.zoom(sourceID: item.id, in: ns))`.
- **Liquid Glass morph (chrome only)**: `GlassEffectContainer(spacing: 16)` + `.glassEffect(.regular.interactive())` + `.glassEffectID(id, in: ns)`.
- **Haptics & Reduce Motion**: `.sensoryFeedback(.selection, trigger:)`; `@Environment(\.accessibilityReduceMotion)` → swap displacement/scale for `.easeInOut(duration: 0.18)` opacity crossfade.
