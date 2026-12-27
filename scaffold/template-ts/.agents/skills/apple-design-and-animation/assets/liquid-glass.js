/**
 * Apple Optical Liquid Glass Engine (v6 — Zero Dependencies, ESM)
 * - Blur BEFORE refraction: blur(...) saturate(...) [brightness(...)] url(#id)
 * - 1:1 CSS-pixel rim precision + 2px outer soft taper + pill scale 20-28
 * - lastKey geometry cache (0ms theme toggles) + 140ms ResizeObserver debounce
 * - Live prefers-reduced-transparency listener + pointer-tracking sheen (--lg-hx/--lg-hy)
 */

export function shouldUseOpticalRefraction({
  isFloatingPrimaryChrome,
  hasRichBackdropUnderneath,
  reducedTransparency = false,
}) {
  if (!isFloatingPrimaryChrome || !hasRichBackdropUnderneath || reducedTransparency) return false;
  const ua = navigator.userAgent;
  return (
    !/Firefox/.test(ua) &&
    !(/Safari/.test(ua) && !/Chrome|Chromium|Edg/.test(ua)) &&
    CSS.supports("backdrop-filter", "url(#lg-test)")
  );
}

export function attachLiquidGlass(shellEl, opts = {}) {
  const o = {
    variant: "regular",   // "regular" (floating toolbars/pills) | "clear" (hero media only)
    profile: "convex",    // "convex" (squircle lens: bars/slider/tab) | "lip" (outer convex + inner concave: iOS 26 Switch)
    bevel: 18,            // Auto-clamped to <= min(22, height * 0.30)
    ior: 1.5,
    scale: null,          // Auto-capped at 20-28 (pills h <= 64px) or 24-32 (larger bars)
    chroma: 0,            // 0 over text/code/lists; 2-4 ONLY on Clear colorful media (<=120k px²)
    blur: null,           // Auto: 4px (regular) | 2.5px (clear) — applied BEFORE url(#id)!
    saturate: 1.75,
    darkBrightness: 0.84,
    fallbackBlur: 8,
    interactive: true,
    enabled: true,
    ...opts,
  };

  const SVG_NS = "http://www.w3.org/2000/svg";
  const resolvedBlur = o.blur ?? (o.variant === "clear" ? 2.5 : 4);
  const reducedTransMQ = window.matchMedia("(prefers-reduced-transparency: reduce)");
  const reducedMotionMQ = window.matchMedia("(prefers-reduced-motion: reduce)");
  const hostEl = shellEl.parentElement || shellEl;

  const isDark = () =>
    document.documentElement.dataset.theme === "dark" ||
    (!document.documentElement.dataset.theme && window.matchMedia("(prefers-color-scheme: dark)").matches);

  const isReducedTrans = () => {
    const manual = document.documentElement.dataset.transparency;
    if (manual === "reduce") return true;
    if (manual === "full") return false;
    return reducedTransMQ.matches;
  };

  const onPointerMove = (e) => {
    if (!o.interactive || reducedMotionMQ.matches || document.documentElement.dataset.motion === "reduce") return;
    const r = hostEl.getBoundingClientRect();
    if (!r.width || !r.height) return;
    hostEl.style.setProperty("--lg-hx", `${((e.clientX - r.left) / r.width) * 100}%`);
    hostEl.style.setProperty("--lg-hy", `${((e.clientY - r.top) / r.height) * 100}%`);
  };
  if (o.interactive) hostEl.addEventListener("pointermove", onPointerMove, { passive: true });

  const preChain = (blurPx) =>
    `blur(${blurPx}px) saturate(${o.saturate})${isDark() ? ` brightness(${o.darkBrightness}) contrast(1.05)` : ""}`;

  const canRefract = shouldUseOpticalRefraction({
    isFloatingPrimaryChrome: true,
    hasRichBackdropUnderneath: true,
    reducedTransparency: false,
  });

  const applyFallback = () => {
    if (isReducedTrans()) {
      shellEl.style.backdropFilter = "";
      shellEl.style.webkitBackdropFilter = "";
      hostEl.dataset.lgMode = "opaque";
      return;
    }
    const f = preChain(o.fallbackBlur);
    shellEl.style.backdropFilter = f;
    shellEl.style.webkitBackdropFilter = f;
    hostEl.dataset.lgMode = "fallback";
  };

  if (!canRefract) {
    applyFallback();
    reducedTransMQ.addEventListener("change", applyFallback);
    let fbEnabled = o.enabled !== false;
    const fbRefresh = () => { if (!fbEnabled) { shellEl.style.backdropFilter = ""; shellEl.style.webkitBackdropFilter = ""; return; } applyFallback(); };
    return {
      supported: false,
      refresh: fbRefresh,
      setEnabled(next) { fbEnabled = Boolean(next); fbRefresh(); },
      destroy() {
        reducedTransMQ.removeEventListener("change", applyFallback);
        if (o.interactive) hostEl.removeEventListener("pointermove", onPointerMove);
        shellEl.style.backdropFilter = "";
        shellEl.style.webkitBackdropFilter = "";
      },
    };
  }

  let defs = document.getElementById("lg-svg-defs");
  if (!defs) {
    const svg = document.createElementNS(SVG_NS, "svg");
    svg.setAttribute("width", "0"); svg.setAttribute("height", "0");
    svg.setAttribute("aria-hidden", "true");
    svg.style.cssText = "position:fixed;width:0;height:0;pointer-events:none;";
    defs = document.createElementNS(SVG_NS, "defs");
    defs.id = "lg-svg-defs";
    svg.appendChild(defs);
    document.body.appendChild(svg);
  }

  const sdRoundedRect = (px, py, hw, hh, r) => {
    const qx = Math.abs(px) - (hw - r);
    const qy = Math.abs(py) - (hh - r);
    return Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - r;
  };
  const smoothstep = (t) => { const x = Math.min(1, Math.max(0, t)); return x * x * (3 - 2 * x); };

  function buildSnellMap(w, h, radius) {
    const sf = Math.min(1, 1600 / Math.max(w, h)); // True 1:1 CSS-pixel rim precision on wide bars
    const mw = Math.max(16, Math.round(w * sf));
    const mh = Math.max(16, Math.round(h * sf));
    const mr = Math.min(radius * sf, mw / 2, mh / 2);
    const bevelPx = Math.min(o.bevel, 22, h * 0.30, w * 0.30);
    const mBevel = Math.max(2, bevelPx * sf);
    const taper = Math.min(5, mBevel * 0.45);
    const hw = mw / 2, hh = mh / 2;

    const canvas = document.createElement("canvas");
    canvas.width = mw; canvas.height = mh;
    const ctx = canvas.getContext("2d");
    const img = ctx.createImageData(mw, mh);
    const dxArr = new Float32Array(mw * mh);
    const dyArr = new Float32Array(mw * mh);
    let maxMag = 0;

    for (let y = 0; y < mh; y++) {
      for (let x = 0; x < mw; x++) {
        const cx = x + 0.5 - hw, cy = y + 0.5 - hh;
        const d = sdRoundedRect(cx, cy, hw, hh, mr);
        if (d >= 0) continue;
        const dist = -d;
        if (dist >= mBevel) continue;

        const t = Math.max(dist / mBevel, 0.02);
        const u = 1 - t;
        const convexSlope = (u * u * u) / Math.pow(Math.max(1e-6, 1 - u * u * u * u), 0.75);
        // Lip Bezel (kube.io iOS 26 Switch): outer convex lip bends track seam, inner gentle concave clears center
        const lipMix = smoothstep((t - 0.35) / 0.65);
        const concaveSlope = -0.32 * u * (1 - u);
        const slope = o.profile === "lip" ? convexSlope * (1 - lipMix) + concaveSlope * lipMix : convexSlope;
        const theta1 = Math.atan(slope);
        const theta2 = Math.asin(Math.min(1, Math.max(-1, Math.sin(theta1) / o.ior)));
        const mag = Math.tan(theta1 - theta2) * bevelPx * smoothstep((mBevel - dist) / taper) * smoothstep(dist / 2);

        const gx = sdRoundedRect(cx + 1, cy, hw, hh, mr) - sdRoundedRect(cx - 1, cy, hw, hh, mr);
        const gy = sdRoundedRect(cx, cy + 1, hw, hh, mr) - sdRoundedRect(cx, cy - 1, hw, hh, mr);
        const len = Math.hypot(gx, gy) || 1;
        const idx = y * mw + x;
        dxArr[idx] = -(gx / len) * mag;
        dyArr[idx] = -(gy / len) * mag;
        const m = Math.hypot(dxArr[idx], dyArr[idx]);
        if (m > maxMag) maxMag = m;
      }
    }

    const norm = maxMag || 1;
    for (let i = 0; i < mw * mh; i++) {
      const p = i * 4;
      img.data[p]     = Math.round(128 + (dxArr[i] / norm) * 127);
      img.data[p + 1] = Math.round(128 + (dyArr[i] / norm) * 127);
      img.data[p + 2] = 128;
      img.data[p + 3] = 255;
    }
    ctx.putImageData(img, 0, 0);
    return { url: canvas.toDataURL("image/png"), maxMag };
  }

  const id = "lg-f-" + Math.random().toString(36).slice(2, 9);
  const filter = document.createElementNS(SVG_NS, "filter");
  filter.setAttribute("id", id);
  filter.setAttribute("filterUnits", "userSpaceOnUse");
  filter.setAttribute("x", "0"); filter.setAttribute("y", "0");
  filter.setAttribute("color-interpolation-filters", "sRGB");

  const feImage = document.createElementNS(SVG_NS, "feImage");
  feImage.setAttribute("x", "0"); feImage.setAttribute("y", "0");
  feImage.setAttribute("result", "map");
  feImage.setAttribute("preserveAspectRatio", "none");
  filter.appendChild(feImage);

  const useChroma = o.chroma > 0 && o.variant === "clear" && (shellEl.offsetWidth * shellEl.offsetHeight <= 120000);
  const disps = [];
  if (useChroma) {
    const masks = [
      "1 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 1 0",
      "0 0 0 0 0  0 1 0 0 0  0 0 0 0 0  0 0 0 1 0",
      "0 0 0 0 0  0 0 0 0 0  0 0 1 0 0  0 0 0 1 0",
    ];
    masks.forEach((m, i) => {
      const dm = document.createElementNS(SVG_NS, "feDisplacementMap");
      dm.setAttribute("in", "SourceGraphic"); dm.setAttribute("in2", "map");
      dm.setAttribute("xChannelSelector", "R"); dm.setAttribute("yChannelSelector", "G");
      dm.setAttribute("result", "d" + i);
      filter.appendChild(dm); disps.push(dm);
      const cm = document.createElementNS(SVG_NS, "feColorMatrix");
      cm.setAttribute("in", "d" + i); cm.setAttribute("type", "matrix"); cm.setAttribute("values", m);
      cm.setAttribute("result", "c" + i);
      filter.appendChild(cm);
    });
    const b1 = document.createElementNS(SVG_NS, "feBlend");
    b1.setAttribute("in", "c0"); b1.setAttribute("in2", "c1"); b1.setAttribute("mode", "screen"); b1.setAttribute("result", "rg");
    filter.appendChild(b1);
    const b2 = document.createElementNS(SVG_NS, "feBlend");
    b2.setAttribute("in", "rg"); b2.setAttribute("in2", "c2"); b2.setAttribute("mode", "screen");
    filter.appendChild(b2);
  } else {
    const dm = document.createElementNS(SVG_NS, "feDisplacementMap");
    dm.setAttribute("in", "SourceGraphic"); dm.setAttribute("in2", "map");
    dm.setAttribute("xChannelSelector", "R"); dm.setAttribute("yChannelSelector", "G");
    filter.appendChild(dm); disps.push(dm);
  }
  defs.appendChild(filter);

  let lastKey = "";
  let isEnabled = o.enabled !== false;
  function ensureMap() {
    const w = Math.round(shellEl.offsetWidth), h = Math.round(shellEl.offsetHeight);
    if (!w || !h) return false;
    const rawR = getComputedStyle(hostEl).borderTopLeftRadius || "0px";
    const radius = rawR.endsWith("%") ? (parseFloat(rawR) / 100) * Math.min(w, h) : (parseFloat(rawR) || 0);
    const key = `${w}x${h}x${Math.round(radius)}x${o.bevel}x${o.ior}x${o.profile}`;
    if (key !== lastKey) {
      lastKey = key;
      const { url, maxMag } = buildSnellMap(w, h, radius);
      const maxScale = h <= 64 ? 28 : 32;
      const baseScale = o.scale ?? Math.min(maxScale, Math.max(8, Math.round(maxMag * 1.6)));
      filter.setAttribute("width", String(w));
      filter.setAttribute("height", String(h));
      feImage.setAttribute("href", url);
      feImage.setAttribute("width", String(w));
      feImage.setAttribute("height", String(h));
      if (disps.length === 3) {
        disps[0].setAttribute("scale", String(baseScale + o.chroma));
        disps[1].setAttribute("scale", String(baseScale));
        disps[2].setAttribute("scale", String(Math.max(2, baseScale - o.chroma)));
      } else {
        disps[0].setAttribute("scale", String(baseScale));
      }
    }
    return true;
  }
  function refresh() {
    if (!isEnabled) {
      shellEl.style.backdropFilter = "";
      shellEl.style.webkitBackdropFilter = "";
      return;
    }
    if (isReducedTrans()) {
      shellEl.style.backdropFilter = "";
      hostEl.dataset.lgMode = "opaque";
      return;
    }
    if (!ensureMap()) return;
    // BLUR FIRST, THEN REFRACT
    shellEl.style.backdropFilter = `${preChain(resolvedBlur)} url(#${id})`;
    hostEl.dataset.lgMode = "optical";
  }
  if (!isEnabled && o.prewarm) ensureMap();

  refresh();
  reducedTransMQ.addEventListener("change", refresh);

  let timer = 0;
  const ro = new ResizeObserver(() => { clearTimeout(timer); timer = setTimeout(refresh, 140); });
  ro.observe(shellEl);

  return {
    supported: true,
    refresh,
    setEnabled(next) {
      isEnabled = Boolean(next);
      refresh();
    },
    destroy() {
      ro.disconnect(); clearTimeout(timer); filter.remove();
      reducedTransMQ.removeEventListener("change", refresh);
      if (o.interactive) hostEl.removeEventListener("pointermove", onPointerMove);
      shellEl.style.backdropFilter = "";
    },
  };
}

/**
 * Role 4: Transient Interactive Liquid Glass ("Morphing Lens" — v6.2)
 * Distilled from real iOS 26 & open-source benchmarks (LeonardSEO/liquid-glass-react,
 * bilalgursen/liquid-glass, 9und30/glassy-liquid):
 * - Crystal-clear zero-blur center (blur: 0, saturate: 1.15, chroma: 0) with narrow 17% rim
 *   so underlying Slider tracks, Switch seams, and Segmented/Tab labels visibly bend!
 * - Pre-sized at expanded lens dimensions and scaled down at rest -> zero map rebuilds while lifting.
 * - Dual-layer crossfade: solid knob fades fast (1 - s * 1.8), glass rim fades in (s),
 *   and stays clear glass mid-flight until settled.
 * - Volume-conserving velocity stretch: scaleX = scale*(1 + pull), scaleY = scale*(1 - pull/2).
 */
export function attachMorphingLens(el, { preset = "tab" } = {}) {
  const presets = {
    tab:       { lift: 1.14, rimRatio: 0.17, scale: 22, blur: 0, saturate: 1.20 },
    segmented: { lift: 1.16, rimRatio: 0.17, scale: 22, blur: 0, saturate: 1.20 },
    switch:    { lift: 1.46, rimRatio: 0.17, scale: 24, blur: 0, saturate: 1.18, profile: "lip" },
    slider:    { lift: 1.56, rimRatio: 0.17, scale: 26, blur: 0, saturate: 1.18 }, // 37x24 -> 58x37.5 iOS 26
  };
  const cfg = presets[preset] || presets.tab;
  const reducedTransMQ = window.matchMedia("(prefers-reduced-transparency: reduce)");
  let instance = null;
  let active = false;
  let destroyed = false;

  const buildInstance = (initiallyEnabled) => {
    if (instance || destroyed) return instance;
    if (reducedTransMQ.matches || document.documentElement.dataset.transparency === "reduce") return null;
    const h = Math.max(24, Math.round(el.offsetHeight || 36));
    const bevel = Math.max(4, Math.round(h * cfg.rimRatio));
    instance = attachLiquidGlass(el, {
      variant: "clear",
      profile: cfg.profile || "convex",
      bevel,
      scale: cfg.scale,
      blur: cfg.blur, // Crystal-clear 0px center so track/text underneath bends crisply!
      saturate: cfg.saturate,
      chroma: 0,
      interactive: false,
      enabled: initiallyEnabled,
      prewarm: true,  // Bake PNG displacement map off the hot path!
      fallbackBlur: 1,
    });
    return instance;
  };

  // Prewarm SVG filter + PNG map during browser idle so the first press/drag is 100% jank-free!
  const scheduleIdle = typeof window.requestIdleCallback === "function"
    ? (fn) => window.requestIdleCallback(fn, { timeout: 300 })
    : (fn) => window.setTimeout(fn, 0);
  scheduleIdle(() => { if (!destroyed && !instance) buildInstance(false); });

  const setActive = (on) => {
    if (on === active) return;
    active = on;
    el.classList.toggle(preset === "tab" || preset === "segmented" ? "is-morphing" : "is-glassifying", on);

    if (!on) {
      instance?.setEnabled(false);
      el.style.backdropFilter = "";
      el.style.webkitBackdropFilter = "";
      return;
    }
    if (reducedTransMQ.matches || document.documentElement.dataset.transparency === "reduce") return;

    if (!instance) {
      buildInstance(true);
    } else {
      instance.setEnabled(true);
    }
  };

  /**
   * Compute volume-conserving lens transform & crossfade opacities from (x, vx, lifted 0..1).
   * Keep the DOM box at (width * lift, height * lift) and pass this output to style.transform / opacity.
   */
  const computeFrame = ({ vx = 0, lifted = 0, stretch = true }) => {
    const s = Math.min(1, Math.max(0, lifted));
    const baseScale = (1 + (cfg.lift - 1) * s) / cfg.lift;
    const pull = stretch ? Math.min(0.14, Math.abs(vx) / 3500) * s : 0;
    return {
      scaleX: baseScale * (1 + pull),
      scaleY: baseScale * (1 - pull / 2),
      knobOpacity: Math.min(1, Math.max(0, 1 - s * 1.8)), // solid white pill fades out fast
      rimOpacity: s,                                      // specular rim fades in with lift
      lift: cfg.lift,
    };
  };

  return {
    setActive,
    computeFrame,
    lift: cfg.lift,
    destroy() {
      destroyed = true;
      setActive(false);
      instance?.destroy();
      instance = null;
    },
  };
}
