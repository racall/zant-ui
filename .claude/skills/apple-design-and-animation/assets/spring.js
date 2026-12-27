/**
 * Apple Fluid Interfaces Physics, Spring Solver & Interactive Liquid Glass Bindings
 * Zero-Dependency ES Module — WWDC18-803 + WWDC23-10158 + iOS 26/27 Morphing Lens Dynamics.
 * Safe to import directly in Web / React / Tauri / Electron or inline verbatim in single-file HTML.
 */

export const APPLE_SPRINGS = Object.freeze({
  smooth:      Object.freeze({ response: 0.35, dampingFraction: 1.00, bounce: 0.00 }), // default, lists, sidebars
  snappy:      Object.freeze({ response: 0.28, dampingFraction: 0.85, bounce: 0.15 }), // switches, segmented pills
  popover:     Object.freeze({ response: 0.24, dampingFraction: 0.95, bounce: 0.05 }), // desktop popovers & menus
  sheet:       Object.freeze({ response: 0.38, dampingFraction: 1.00, bounce: 0.00 }), // sheets, dialogs, palettes
  press:       Object.freeze({ response: 0.20, dampingFraction: 0.90, bounce: 0.10 }), // button press release
  interactive: Object.freeze({ response: 0.15, dampingFraction: 1.00, bounce: 0.00 }), // high-freq gesture follow
  bouncy:      Object.freeze({ response: 0.40, dampingFraction: 0.70, bounce: 0.30 }), // low-freq delight ONLY
});

/**
 * Convert Apple (response, dampingFraction) into classical (mass, stiffness, damping).
 * Note: for bounce >= 0, dampingFraction = 1 - bounce.
 */
export function toSpringPhysics(response = 0.35, dampingFraction = 1.0, mass = 1) {
  const safeResponse = Math.max(0.05, response);
  const safeDamping = Math.max(0.1, dampingFraction);
  const omega = (2 * Math.PI) / safeResponse;
  return {
    mass,
    stiffness: omega * omega * mass,
    damping: 2 * omega * safeDamping * mass,
  };
}

/**
 * WWDC18-803 Velocity Projection: predict resting offset from release velocity (px/s).
 * @param {number} velocity - Release velocity in px/s
 * @param {0.998 | 0.99} r  - 0.998 = normal (free throw / PiP), 0.99 = fast (pagers / sheet dismiss)
 */
export function project(velocity, r = 0.998) {
  return (velocity / 1000) * (r / (1 - r));
}

/**
 * UIKit Classic Rubberbanding Overscroll Resistance (c = 0.55).
 * Asymptotically approaches `dimension` without ever reaching it.
 */
export function rubberBand(overscroll, dimension, c = 0.55) {
  if (!overscroll || dimension <= 0) return 0;
  const abs = Math.abs(overscroll);
  const offset = (1 - 1 / ((abs * c) / dimension + 1)) * dimension;
  return Math.sign(overscroll) * offset;
}

/**
 * Exponential pause decay for pointer release velocity.
 * Prevents wild flings if the user pauses briefly before lifting their finger/mouse.
 */
export function releaseVelocityDecay(velocity, elapsedMsSinceLastMove, maxVelocity = 1400) {
  const factor = Math.exp(-Math.max(0, elapsedMsSinceLastMove - 18) / 28);
  const decayed = velocity * factor;
  return Math.max(-maxVelocity, Math.min(maxVelocity, decayed));
}

function prefersReducedMotion() {
  if (typeof document !== "undefined" && document.documentElement?.dataset?.motion === "reduce") {
    return true;
  }
  if (typeof document !== "undefined" && document.documentElement?.dataset?.motion === "full") {
    return false;
  }
  return (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

/**
 * Interruptible, velocity-preserving 1D rAF spring solver.
 * Uses outer dt clamp (<= 32ms) + 120Hz semi-implicit Euler substeps for unconditional stability
 * at 30Hz, 60Hz, 120Hz, and after background-tab resumes.
 */
export function createSpring({
  value = 0,
  response = 0.35,
  dampingFraction = 1.0,
  mass = 1,
  precision = 0.05,
  velocityPrecision = 0.5,
  respectReducedMotion = true,
  onUpdate,
  onRest,
} = {}) {
  let { stiffness, damping } = toSpringPhysics(response, dampingFraction, mass);
  let x = value;
  let v = 0;
  let target = value;
  let rafId = 0;
  let lastT = 0;

  function integrate(dtSeconds) {
    let remaining = Math.min(Math.max(0, dtSeconds), 0.032);
    const maxSubstep = 1 / 120;
    while (remaining > 0) {
      const h = Math.min(remaining, maxSubstep);
      const a = (-stiffness * (x - target) - damping * v) / mass;
      v += a * h;
      x += v * h;
      remaining -= h;
    }
  }

  function step(now) {
    const dt = (now - lastT) / 1000;
    lastT = now;
    integrate(dt);

    if (Math.abs(target - x) < precision && Math.abs(v) < velocityPrecision) {
      x = target;
      v = 0;
      rafId = 0;
      onUpdate?.(x, v);
      onRest?.(x);
      return;
    }
    onUpdate?.(x, v);
    rafId = requestAnimationFrame(step);
  }

  function jump(next) {
    if (rafId) {
      cancelAnimationFrame(rafId);
      rafId = 0;
    }
    x = target = next;
    v = 0;
    onUpdate?.(x, v);
  }

  function reconfigure(nextResponse, nextDampingFraction, nextMass = mass) {
    const phys = toSpringPhysics(nextResponse, nextDampingFraction, nextMass);
    stiffness = phys.stiffness;
    damping = phys.damping;
  }

  function setTarget(next, initialVelocity) {
    target = next;
    if (typeof initialVelocity === "number" && Number.isFinite(initialVelocity)) {
      v = initialVelocity;
    }
    if (respectReducedMotion && prefersReducedMotion()) {
      jump(next);
      onRest?.(x);
      return;
    }
    if (!rafId && typeof requestAnimationFrame === "function") {
      lastT = performance.now();
      rafId = requestAnimationFrame(step);
    }
  }

  function stop() {
    if (rafId) {
      cancelAnimationFrame(rafId);
      rafId = 0;
    }
    v = 0;
  }

  return {
    get value() { return x; },
    get velocity() { return v; },
    get target() { return target; },
    get isAnimating() { return rafId !== 0; },
    reconfigure,
    jump,
    setTarget,
    stop,
    destroy: stop,
    /** Deterministic step helper for headless tests */
    _stepForTest(dtSeconds) {
      integrate(dtSeconds);
      onUpdate?.(x, v);
      return { x, v };
    },
  };
}

/**
 * Volume-conserving velocity stretch for iOS 26 Liquid Glass Morphing Lenses.
 * Elongates along travel axis and subtly narrows perpendicular axis while moving:
 *   pull = min(maxPull, |v| / velocityScale) * liftProgress
 *   scaleX = base * (1 + pull), scaleY = base * (1 - pull / 2)
 */
export function liquidStretch(velocity, opts = {}) {
  const {
    maxPull = 0.14,
    velocityScale = 3500,
    lift = 1,
    liftProgress = 1,
    morphThreshold = 30,
  } = opts;
  if (prefersReducedMotion()) {
    return { scaleX: 1, scaleY: 1, pull: 0, morphing: false, intensity: 0 };
  }
  const s = Math.max(0, Math.min(1, liftProgress));
  const speed = Math.abs(velocity);
  const pull = Math.min(maxPull, speed / velocityScale) * s;
  const base = 1 + (lift - 1) * s;
  return {
    scaleX: base * (1 + pull),
    scaleY: base * (1 - pull / 2),
    pull,
    morphing: speed > morphThreshold || s > 0.05,
    intensity: Math.min(1, pull / maxPull),
  };
}

function clamp(n, min, max) {
  return Math.max(min, Math.min(max, n));
}

function setLensState(el, className, active, lens, onLensActive) {
  if (el && className) el.classList.toggle(className, active);
  lens?.setActive?.(active);
  onLensActive?.(active);
}

/**
 * 1. bindLiquidSwitch — Click + Pointer-Capture Drag + End Rubberband + Lip-Bezel Droplet
 * Backward compatible with bindLiquidSwitch(switchEl, 240) OR full options object:
 *   bindLiquidSwitch(switchEl, { knobEl, travel, checked, lift: 1.46, lens, onLensActive, onChange })
 */
export function bindLiquidSwitch(switchEl, optsOrDuration = {}) {
  if (!switchEl || typeof switchEl.addEventListener !== "function") return () => {};

  // Backward-compatible simple class-toggle mode when passed a number
  if (typeof optsOrDuration === "number") {
    const durationMs = optsOrDuration;
    let timer = 0;
    const triggerMorph = () => {
      if (prefersReducedMotion()) return;
      clearTimeout(timer);
      switchEl.classList.add("is-glassifying");
      timer = setTimeout(() => switchEl.classList.remove("is-glassifying"), durationMs);
    };
    const onDown = () => {
      if (prefersReducedMotion()) return;
      clearTimeout(timer);
      switchEl.classList.add("is-glassifying");
    };
    const onUp = () => {
      clearTimeout(timer);
      timer = setTimeout(() => switchEl.classList.remove("is-glassifying"), 160);
    };
    switchEl.addEventListener("pointerdown", onDown);
    switchEl.addEventListener("pointerup", onUp);
    switchEl.addEventListener("pointercancel", onUp);
    switchEl.addEventListener("click", triggerMorph);
    return () => {
      clearTimeout(timer);
      switchEl.removeEventListener("pointerdown", onDown);
      switchEl.removeEventListener("pointerup", onUp);
      switchEl.removeEventListener("pointercancel", onUp);
      switchEl.removeEventListener("click", triggerMorph);
    };
  }

  const {
    knobEl = switchEl.querySelector(".apple-switch-knob"),
    travel = 20,
    checked: initialChecked = switchEl.getAttribute("aria-checked") === "true",
    lift = 1.46,
    maxOverdrag = 10,
    lens = null,
    onLensActive = null,
    onChange = null,
  } = optsOrDuration;

  let isChecked = Boolean(initialChecked);
  let dragging = false;
  let moved = false;
  let pointerId = null;
  let startX = 0;
  let startPos = isChecked ? travel : 0;
  let lastX = 0;
  let lastTime = 0;
  let vx = 0;
  let lensActive = false;

  const updateLensActive = (next) => {
    if (next === lensActive) return;
    lensActive = next;
    setLensState(switchEl, "is-glassifying", next, lens, onLensActive);
  };

  const render = (x, vel) => {
    if (!knobEl) return;
    const lifted = dragging || Math.abs(posSpring.target - x) > 1.5 || Math.abs(vel) > 30 ? 1 : 0;
    const st = liquidStretch(vel, { lift, liftProgress: lifted });
    knobEl.style.setProperty("--switch-x", `${x.toFixed(2)}px`);
    knobEl.style.transform = `translate3d(${x.toFixed(2)}px, 0, 0) scale(${st.scaleX.toFixed(4)}, ${st.scaleY.toFixed(4)})`;
    if (!dragging && Math.abs(posSpring.target - x) < 1.5 && Math.abs(vel) < 30) {
      updateLensActive(false);
    }
  };

  const posSpring = createSpring({
    value: isChecked ? travel : 0,
    response: APPLE_SPRINGS.snappy.response,
    dampingFraction: APPLE_SPRINGS.snappy.dampingFraction,
    precision: 0.25,
    velocityPrecision: 5,
    onUpdate: render,
    onRest: () => {
      if (!dragging) updateLensActive(false);
    },
  });

  const commit = (nextChecked, releaseVel = 0) => {
    const changed = nextChecked !== isChecked;
    isChecked = nextChecked;
    switchEl.setAttribute("aria-checked", String(isChecked));
    switchEl.classList.toggle("is-on", isChecked);
    posSpring.reconfigure(APPLE_SPRINGS.snappy.response, APPLE_SPRINGS.snappy.dampingFraction);
    if (!prefersReducedMotion()) updateLensActive(true);
    posSpring.setTarget(isChecked ? travel : 0, releaseVel);
    if (changed) onChange?.(isChecked);
  };

  const onPointerDown = (e) => {
    if (e.button && e.button !== 0) return;
    dragging = true;
    moved = false;
    pointerId = e.pointerId;
    startX = lastX = e.clientX;
    startPos = posSpring.value;
    lastTime = performance.now();
    vx = 0;
    switchEl.setPointerCapture?.(e.pointerId);
    posSpring.reconfigure(APPLE_SPRINGS.interactive.response, APPLE_SPRINGS.interactive.dampingFraction);
    if (!prefersReducedMotion()) updateLensActive(true);
    render(posSpring.value, 0);
  };

  const onPointerMove = (e) => {
    if (!dragging || e.pointerId !== pointerId) return;
    const now = performance.now();
    const dt = Math.max(1, now - lastTime);
    const dx = e.clientX - startX;
    if (Math.abs(dx) > 3) moved = true;
    vx = ((e.clientX - lastX) / dt) * 1000;
    lastX = e.clientX;
    lastTime = now;

    const raw = startPos + dx;
    let mapped = raw;
    if (raw < 0) mapped = rubberBand(raw, maxOverdrag);
    else if (raw > travel) mapped = travel + rubberBand(raw - travel, maxOverdrag);
    posSpring.setTarget(mapped);
  };

  const onPointerUp = (e) => {
    if (!dragging || e.pointerId !== pointerId) return;
    dragging = false;
    switchEl.releasePointerCapture?.(e.pointerId);
    const releaseVel = releaseVelocityDecay(vx, performance.now() - lastTime, 1200);
    if (!moved) {
      commit(!isChecked, 0);
    } else {
      const projected = posSpring.value + project(releaseVel, 0.99);
      commit(projected >= travel * 0.5, releaseVel);
    }
  };

  const onKeyDown = (e) => {
    if (e.key === " " || e.key === "Enter") {
      e.preventDefault();
      commit(!isChecked, 0);
    }
  };

  switchEl.addEventListener("pointerdown", onPointerDown);
  switchEl.addEventListener("pointermove", onPointerMove);
  switchEl.addEventListener("pointerup", onPointerUp);
  switchEl.addEventListener("pointercancel", onPointerUp);
  switchEl.addEventListener("keydown", onKeyDown);
  render(posSpring.value, 0);

  return {
    setChecked: (v) => commit(Boolean(v), 0),
    get checked() { return isChecked; },
    destroy() {
      posSpring.destroy();
      switchEl.removeEventListener("pointerdown", onPointerDown);
      switchEl.removeEventListener("pointermove", onPointerMove);
      switchEl.removeEventListener("pointerup", onPointerUp);
      switchEl.removeEventListener("pointercancel", onPointerUp);
      switchEl.removeEventListener("keydown", onKeyDown);
    },
  };
}

/**
 * 2. bindLiquidSlider — Sibling Morphing Lens over opacity:0 <input type="range">
 * Supports pointer-capture drag, velocity-coupled volume-preserving stretch,
 * and 0% / 100% end-overdrag rubberbanding (up to 18px) with CSS track stretch vars.
 */
export function bindLiquidSlider(sliderEl, opts = {}) {
  if (!sliderEl || typeof sliderEl.addEventListener !== "function") return { destroy() {} };

  const {
    inputEl = sliderEl.querySelector('input[type="range"]'),
    thumbEl = sliderEl.querySelector(".apple-slider-thumb"),
    fillEl = sliderEl.querySelector(".apple-slider-fill"),
    min = Number(inputEl?.min ?? 0),
    max = Number(inputEl?.max ?? 100),
    step = Number(inputEl?.step ?? 1),
    value: initialValue = Number(inputEl?.value ?? 50),
    lift = 1.56,
    maxOverdrag = 18,
    lens = null,
    onLensActive = null,
    onChange = null,
  } = opts;

  let currentVal = clamp(initialValue, min, max);
  let dragging = false;
  let pointerId = null;
  let lastX = 0;
  let lastTime = 0;
  let vx = 0;
  let overdragPx = 0;
  let lensActive = false;

  const valToRatio = (v) => (max === min ? 0 : clamp((v - min) / (max - min), 0, 1));
  const snapStep = (v) => {
    const snapped = min + Math.round((v - min) / step) * step;
    return clamp(Number(snapped.toFixed(6)), min, max);
  };

  const updateLensActive = (next) => {
    if (next === lensActive) return;
    lensActive = next;
    setLensState(thumbEl, "is-glassifying", next, lens, onLensActive);
  };

  const render = () => {
    const ratio = clamp(ratioSpring.value, 0, 1);
    const over = overdragSpring.value;
    const width = sliderEl.getBoundingClientRect?.().width || 240;
    const px = ratio * width + over;
    const velPx = ratioSpring.velocity * width + overdragSpring.velocity;
    const lifted = dragging || Math.abs(ratioSpring.target - ratio) > 0.004 || Math.abs(over) > 0.5 ? 1 : 0;
    const st = liquidStretch(velPx, { lift, liftProgress: lifted });

    if (fillEl) {
      fillEl.style.width = `${(ratio * 100).toFixed(3)}%`;
    }
    sliderEl.style.setProperty("--track-stretch-left", `${Math.max(0, -over).toFixed(2)}px`);
    sliderEl.style.setProperty("--track-stretch-right", `${Math.max(0, over).toFixed(2)}px`);

    if (thumbEl) {
      thumbEl.style.left = `${px.toFixed(2)}px`;
      thumbEl.style.transform = `translate3d(-50%, -50%, 0) scale(${st.scaleX.toFixed(4)}, ${st.scaleY.toFixed(4)})`;
    }

    if (!dragging && Math.abs(ratioSpring.target - ratio) < 0.004 && Math.abs(over) < 0.5 && Math.abs(velPx) < 30) {
      updateLensActive(false);
    }
  };

  const ratioSpring = createSpring({
    value: valToRatio(currentVal),
    response: APPLE_SPRINGS.interactive.response,
    dampingFraction: APPLE_SPRINGS.interactive.dampingFraction,
    precision: 0.001,
    velocityPrecision: 0.02,
    onUpdate: render,
    onRest: render,
  });

  const overdragSpring = createSpring({
    value: 0,
    response: APPLE_SPRINGS.snappy.response,
    dampingFraction: APPLE_SPRINGS.snappy.dampingFraction,
    precision: 0.2,
    velocityPrecision: 4,
    onUpdate: render,
    onRest: render,
  });

  const setFromClientX = (clientX) => {
    const rect = sliderEl.getBoundingClientRect();
    if (!rect.width) return;
    const localX = clientX - rect.left;
    const rawRatio = localX / rect.width;

    if (rawRatio < 0) {
      overdragPx = rubberBand(localX, maxOverdrag);
    } else if (rawRatio > 1) {
      overdragPx = rubberBand(localX - rect.width, maxOverdrag);
    } else {
      overdragPx = 0;
    }

    const nextRatio = clamp(rawRatio, 0, 1);
    const nextVal = snapStep(min + nextRatio * (max - min));
    ratioSpring.setTarget(nextRatio);
    overdragSpring.setTarget(overdragPx);

    if (nextVal !== currentVal) {
      currentVal = nextVal;
      if (inputEl) inputEl.value = String(currentVal);
      onChange?.(currentVal);
    }
  };

  const onPointerDown = (e) => {
    if (e.button && e.button !== 0) return;
    dragging = true;
    pointerId = e.pointerId;
    lastX = e.clientX;
    lastTime = performance.now();
    vx = 0;
    sliderEl.setPointerCapture?.(e.pointerId);
    ratioSpring.reconfigure(APPLE_SPRINGS.interactive.response, APPLE_SPRINGS.interactive.dampingFraction);
    if (!prefersReducedMotion()) updateLensActive(true);
    setFromClientX(e.clientX);
  };

  const onPointerMove = (e) => {
    if (!dragging || e.pointerId !== pointerId) return;
    const now = performance.now();
    const dt = Math.max(1, now - lastTime);
    vx = ((e.clientX - lastX) / dt) * 1000;
    lastX = e.clientX;
    lastTime = now;
    setFromClientX(e.clientX);
  };

  const onPointerUp = (e) => {
    if (!dragging || e.pointerId !== pointerId) return;
    dragging = false;
    sliderEl.releasePointerCapture?.(e.pointerId);
    ratioSpring.reconfigure(APPLE_SPRINGS.snappy.response, APPLE_SPRINGS.snappy.dampingFraction);
    ratioSpring.setTarget(valToRatio(currentVal));
    overdragSpring.setTarget(0, releaseVelocityDecay(vx * 0.25, performance.now() - lastTime, 600));
  };

  const onNativeInput = () => {
    const nextVal = clamp(Number(inputEl.value), min, max);
    if (nextVal === currentVal) return;
    currentVal = nextVal;
    ratioSpring.setTarget(valToRatio(currentVal));
    onChange?.(currentVal);
  };

  sliderEl.addEventListener("pointerdown", onPointerDown);
  sliderEl.addEventListener("pointermove", onPointerMove);
  sliderEl.addEventListener("pointerup", onPointerUp);
  sliderEl.addEventListener("pointercancel", onPointerUp);
  inputEl?.addEventListener("input", onNativeInput);
  render();

  return {
    get value() { return currentVal; },
    setValue(v) {
      currentVal = snapStep(v);
      if (inputEl) inputEl.value = String(currentVal);
      ratioSpring.setTarget(valToRatio(currentVal));
    },
    destroy() {
      ratioSpring.destroy();
      overdragSpring.destroy();
      sliderEl.removeEventListener("pointerdown", onPointerDown);
      sliderEl.removeEventListener("pointermove", onPointerMove);
      sliderEl.removeEventListener("pointerup", onPointerUp);
      sliderEl.removeEventListener("pointercancel", onPointerUp);
      inputEl?.removeEventListener("input", onNativeInput);
    },
  };
}

/**
 * 3. bindLiquidSegmented — Tap + Pointer-Capture Draggable Sibling Lens across Segments
 * Implements 3-sibling DOM contract (overflow: visible container, sibling lens on top),
 * whole-control subtle swell on press, velocity-projected snap, and soft-wall rubberbanding.
 */
export function bindLiquidSegmented(containerEl, opts = {}) {
  if (!containerEl || typeof containerEl.addEventListener !== "function") return { destroy() {} };

  const {
    items = Array.from(containerEl.querySelectorAll('[role="tab"], [role="radio"], button')),
    pillEl = containerEl.querySelector(".lg-active-pill"),
    activeIndex: initialIndex = 0,
    lift = 1.16,
    swellScale = 1.015,
    maxOverdrag = 14,
    lens = null,
    onLensActive = null,
    onChange = null,
  } = opts;

  let activeIdx = clamp(initialIndex, 0, Math.max(0, items.length - 1));
  let dragging = false;
  let moved = false;
  let pointerId = null;
  let startX = 0;
  let lastX = 0;
  let lastTime = 0;
  let vx = 0;
  let dragOffset = 0;
  let lensActive = false;

  const measureSlot = (idx) => {
    const el = items[idx];
    if (!el) return { x: 0, w: 60 };
    return { x: el.offsetLeft || 0, w: el.offsetWidth || 60 };
  };

  const updateLensActive = (next) => {
    if (next === lensActive) return;
    lensActive = next;
    setLensState(pillEl, "is-morphing", next, lens, onLensActive);
  };

  const render = () => {
    if (!pillEl) return;
    const x = xSpring.value;
    const w = wSpring.value;
    const vel = xSpring.velocity;
    const moving = Math.abs(xSpring.target - x) > 1.5 || Math.abs(vel) > 30;
    const lifted = dragging || moving ? 1 : 0;
    const st = liquidStretch(vel, { lift, liftProgress: lifted });

    pillEl.style.width = `${w.toFixed(2)}px`;
    pillEl.style.transform = `translate3d(${x.toFixed(2)}px, 0, 0) scale(${st.scaleX.toFixed(4)}, ${st.scaleY.toFixed(4)})`;

    if (!dragging && !moving) {
      updateLensActive(false);
    }
  };

  const initSlot = measureSlot(activeIdx);
  const xSpring = createSpring({
    value: initSlot.x,
    response: APPLE_SPRINGS.snappy.response,
    dampingFraction: APPLE_SPRINGS.snappy.dampingFraction,
    precision: 0.3,
    velocityPrecision: 5,
    onUpdate: render,
    onRest: render,
  });

  const wSpring = createSpring({
    value: initSlot.w,
    response: APPLE_SPRINGS.snappy.response,
    dampingFraction: APPLE_SPRINGS.snappy.dampingFraction,
    precision: 0.3,
    velocityPrecision: 5,
    onUpdate: render,
  });

  const selectIndex = (idx, releaseVel = 0) => {
    const nextIdx = clamp(idx, 0, Math.max(0, items.length - 1));
    const changed = nextIdx !== activeIdx;
    activeIdx = nextIdx;
    items.forEach((item, i) => {
      item.setAttribute("aria-selected", String(i === activeIdx));
      item.classList.toggle("is-active", i === activeIdx);
    });
    const slot = measureSlot(activeIdx);
    xSpring.reconfigure(APPLE_SPRINGS.snappy.response, APPLE_SPRINGS.snappy.dampingFraction);
    if (!prefersReducedMotion()) updateLensActive(true);
    xSpring.setTarget(slot.x, releaseVel);
    wSpring.setTarget(slot.w);
    if (changed) onChange?.(activeIdx, items[activeIdx]);
  };

  const nearestIndexForCenter = (centerX) => {
    let best = 0;
    let bestDist = Infinity;
    for (let i = 0; i < items.length; i++) {
      const s = measureSlot(i);
      const dist = Math.abs(s.x + s.w * 0.5 - centerX);
      if (dist < bestDist) {
        bestDist = dist;
        best = i;
      }
    }
    return best;
  };

  const onPointerDown = (e) => {
    if (e.button && e.button !== 0 || !items.length) return;
    dragging = true;
    moved = false;
    pointerId = e.pointerId;
    startX = lastX = e.clientX;
    lastTime = performance.now();
    vx = 0;
    const rect = containerEl.getBoundingClientRect();
    const localX = e.clientX - rect.left;
    dragOffset = localX - (xSpring.value + wSpring.value * 0.5);
    containerEl.setPointerCapture?.(e.pointerId);
    xSpring.reconfigure(APPLE_SPRINGS.interactive.response, APPLE_SPRINGS.interactive.dampingFraction);
    if (!prefersReducedMotion()) {
      updateLensActive(true);
      if (swellScale !== 1) containerEl.style.transform = `scale(${swellScale})`;
    }
    render();
  };

  const onPointerMove = (e) => {
    if (!dragging || e.pointerId !== pointerId) return;
    const now = performance.now();
    const dt = Math.max(1, now - lastTime);
    if (Math.abs(e.clientX - startX) > 4) moved = true;
    vx = ((e.clientX - lastX) / dt) * 1000;
    lastX = e.clientX;
    lastTime = now;

    if (!moved) return;
    const rect = containerEl.getBoundingClientRect();
    const first = measureSlot(0);
    const last = measureSlot(items.length - 1);
    const rawX = e.clientX - rect.left - wSpring.value * 0.5 - dragOffset * 0.35;

    let mapped = rawX;
    if (rawX < first.x) mapped = first.x + rubberBand(rawX - first.x, maxOverdrag);
    else if (rawX > last.x) mapped = last.x + rubberBand(rawX - last.x, maxOverdrag);

    xSpring.setTarget(mapped);
    const hoveredIdx = nearestIndexForCenter(mapped + wSpring.value * 0.5);
    wSpring.setTarget(measureSlot(hoveredIdx).w);
  };

  const onPointerUp = (e) => {
    if (!dragging || e.pointerId !== pointerId) return;
    dragging = false;
    containerEl.releasePointerCapture?.(e.pointerId);
    containerEl.style.transform = "";
    const releaseVel = releaseVelocityDecay(vx, performance.now() - lastTime, 1400);

    if (!moved) {
      const rect = containerEl.getBoundingClientRect();
      const clickedIdx = nearestIndexForCenter(e.clientX - rect.left);
      selectIndex(clickedIdx, 0);
    } else {
      const projectedCenter = xSpring.value + wSpring.value * 0.5 + project(releaseVel, 0.99);
      selectIndex(nearestIndexForCenter(projectedCenter), releaseVel);
    }
  };

  containerEl.addEventListener("pointerdown", onPointerDown);
  containerEl.addEventListener("pointermove", onPointerMove);
  containerEl.addEventListener("pointerup", onPointerUp);
  containerEl.addEventListener("pointercancel", onPointerUp);
  render();

  return {
    get activeIndex() { return activeIdx; },
    selectIndex,
    refresh() {
      const slot = measureSlot(activeIdx);
      xSpring.jump(slot.x);
      wSpring.jump(slot.w);
    },
    destroy() {
      xSpring.destroy();
      wSpring.destroy();
      containerEl.removeEventListener("pointerdown", onPointerDown);
      containerEl.removeEventListener("pointermove", onPointerMove);
      containerEl.removeEventListener("pointerup", onPointerUp);
      containerEl.removeEventListener("pointercancel", onPointerUp);
    },
  };
}

/**
 * 4. bindLiquidTabBar — Floating iOS 26 Tab Bar HeldLens (Tap + Hold-and-Drag across Tabs)
 * Built on the exact 3-sibling HeldLens physics with overflow-visible lens swell & velocity snap.
 */
export function bindLiquidTabBar(barEl, opts = {}) {
  return bindLiquidSegmented(barEl, {
    lift: 1.14,
    swellScale: 1.01,
    maxOverdrag: 16,
    ...opts,
  });
}
