#!/usr/bin/env node
/**
 * Automated Apple UI & Motion Audit Gate (v6.4)
 * Usage: node scripts/audit-apple-ui.mjs <file1> [file2 ...]
 * Exits non-zero if any hard veto is found.
 */
import fs from "node:fs";

const files = process.argv.slice(2);
if (!files.length) {
  console.error("Usage: node scripts/audit-apple-ui.mjs <html|css|js|tsx ...>");
  process.exit(2);
}

const VETO_RULES = [
  { id: "BAN_TRANSITION_ALL", re: /\btransition-all\b/g, msg: "Forbid transition-all; whitelist explicit GPU properties" },
  { id: "BAN_EASE_IN_OUT", re: /\bease-in-out\b/g, msg: "Forbid ease-in-out on interactive transitions; use Apple spring or cubic-bezier(0.22,1,0.36,1)" },
  { id: "BAN_ANIMATE_BOUNCE", re: /\banimate-bounce\b/g, msg: "Forbid Tailwind animate-bounce" },
  { id: "BAN_HOVER_SCALE_105", re: /\bhover:scale-105\b/g, msg: "Forbid plastic hover:scale-105" },
  { id: "BAN_HOVER_LIFT", re: /\bhover:-translate-y-1\b/g, msg: "Forbid floaty card hover:-translate-y-1" },
  { id: "BAN_RAINBOW_GRADIENT", re: /from-indigo-\d+\s+to-purple-\d+/g, msg: "Forbid generic AI indigo->purple gradients" },
  { id: "BAN_DARK_SLATE_HEX", re: /\bbg-(?:gray|slate)-900\b/g, msg: "Forbid hardcoded bg-gray-900/bg-slate-900; use --surface-base (#1C1C1E)" },
  { id: "BAN_HEAVY_SHADOW", re: /\bshadow-(?:lg|xl|2xl)\b/g, msg: "Forbid muddy shadow-lg/xl on Apple surfaces" },
  { id: "BAN_REVERSED_GLASS_ORDER", re: /(?:backdrop-filter\s*:|backdropFilter\s*=)[^;\n]*url\([^)]+\)[^;\n]*blur\(/gi, msg: "Wrong filter order (CSS or JS): put blur() BEFORE url(#id)" },
  { id: "BAN_DESTROY_ON_RELEASE", re: /(?:pointerup|onRest|onEnd|onSettle)[\s\S]{0,160}\.destroy\s*\(/g, msg: "Never call lens.destroy() on pointerup/onRest (forces sync PNG rebuild on next press); use setActive(false) and destroy() only on unmount" },
  { id: "BAN_GLOBAL_TRANSFORM_NONE", re: /prefers-reduced-motion[\s\S]{0,240}transform\s*:\s*none\s*!important/gi, msg: "Forbid global transform:none !important in prefers-reduced-motion" },
  { id: "BAN_NATIVE_RANGE_THUMB_GLASS", re: /::-(?:webkit-slider|moz-range)-thumb\s*\{[^}]*backdrop-filter/gi, msg: "Native range thumb cannot host SVG Liquid Glass refraction; overlay a real DOM .apple-slider-thumb over opacity:0 <input type='range'>" },
  { id: "BAN_CLICK_FOCUS_RING", re: /:focus(?!-visible|-within)[^{]*\{[^}]*(?:outline\s*:\s*(?!none|0\b)|box-shadow\s*:[^;]*var\(--accent\))/gi, msg: "Use :focus-visible (never bare :focus) for 3px keyboard focus rings so mouse clicks never flash focus rings" },
  { id: "BAN_DISABLED_GLASS_REFRACTION", re: /(?::disabled|\[aria-disabled=["']true["']\])[^{]*\{[^}]*(?:backdrop-filter\s*:\s*(?!none)|url\(#)/gi, msg: "Disabled controls (~55% opacity) must disable backdrop-filter refraction and specular highlights" },
];

let totalErrors = 0;
for (const file of files) {
  const src = fs.readFileSync(file, "utf8");
  const errors = [];
  for (const rule of VETO_RULES) {
    const matches = src.match(rule.re);
    if (matches) errors.push(`[${rule.id}] (${matches.length}x) ${rule.msg}`);
  }
  const hasDisp = /feDisplacementMap/.test(src);
  const hasSRGB = /color-interpolation-filters\s*(?:=|['"]\s*,)\s*['"]sRGB['"]/.test(src);
  const hasFilterUnits = /filterUnits\s*(?:=|['"]\s*,)\s*['"]userSpaceOnUse['"]/.test(src);
  if (hasDisp && !hasSRGB) {
    errors.push(`[MISSING_SRGB] feDisplacementMap used without color-interpolation-filters="sRGB"`);
  }
  if (hasDisp && !hasFilterUnits) {
    errors.push(`[MISSING_FILTER_UNITS] feDisplacementMap filter missing filterUnits="userSpaceOnUse"`);
  }
  // 1. Catch .lg-content double-painting (non-transparent background)
  const lgContentBlocks = src.match(/\.lg-content\s*\{[^}]*\}/g) || [];
  for (const blk of lgContentBlocks) {
    const bg = blk.match(/background(?:-color)?\s*:\s*([^;!}]+)/i);
    if (bg && !/^\s*transparent\s*$/i.test(bg[1])) {
      errors.push(`[DOUBLE_PAINT_LG_CONTENT] .lg-content must use background: transparent (found: ${bg[1].trim()})`);
    }
  }
  // 2. Catch overflow: hidden/clip on interactive Liquid Glass host containers (clips +4-5px HeldLens!)
  const hostOverflowBlocks = src.match(/(?:\.lg-root|\.apple-switch|\.apple-slider|\.apple-segmented|\.tab-bar)[^{]*\{[^}]*\}/g) || [];
  for (const blk of hostOverflowBlocks) {
    if (!/\.lg-refract-shell/.test(blk) && /\boverflow\s*:\s*(?:hidden|clip)\b/i.test(blk)) {
      const sel = blk.split("{")[0].trim();
      errors.push(`[CLIPPED_LENS_CONTAINER] ${sel} sets overflow:hidden/clip, which clips the +4-5px overflowing HeldLens (keep overflow:visible on host, overflow:hidden only on .lg-refract-shell)`);
    }
  }
  // 3. Catch foggy blur (>= 2px) on transient interactive Morphing Lens states
  const morphBlocks = src.match(/\.(?:is-morphing|is-glassifying)[^{]*\{[^}]*\}/g) || [];
  for (const blk of morphBlocks) {
    const blurMatch = blk.match(/blur\(\s*(\d+(?:\.\d+)?)px\s*\)/i);
    if (blurMatch && parseFloat(blurMatch[1]) >= 2) {
      errors.push(`[FOGGY_INTERACTIVE_LENS] Interactive lens uses blur(${blurMatch[1]}px); keep center crystal-clear (0-1px) so track/text bends crisply`);
    }
  }
  // 4. Catch missing Transient Interactive Liquid Glass across ALL 4 controls (Switch, Slider, Segmented, Tab Bar)
  const hasSwitchOrTab = /role\s*=\s*["'](?:switch|tablist|radiogroup)["']|apple-switch|apple-segmented/i.test(src);
  const hasSlider = /type\s*=\s*["']range["']|role\s*=\s*["']slider["']|apple-slider/i.test(src);
  const hasMorphingGlass = /is-morphing|is-glassifying|attachMorphingLens|liquidStretch|bindLiquidSwitch|bindLiquidSlider|bindLiquidSegmented|bindLiquidTabBar/.test(src);
  if ((hasSwitchOrTab || hasSlider) && !hasMorphingGlass) {
    errors.push(`[MISSING_INTERACTIVE_LIQUID_GLASS] Switch/Slider/Segmented/Tab controls found without transient Liquid Glass morphing (attachMorphingLens / bindLiquid* / is-morphing / is-glassifying)`);
  }
  if (hasSlider && !/apple-slider-thumb|bindLiquidSlider|attachMorphingLens/.test(src)) {
    errors.push(`[NATIVE_SLIDER_NO_LENS] Slider found without custom DOM lens thumb (.apple-slider-thumb / bindLiquidSlider / attachMorphingLens)`);
  }
  // 5. Catch nested backdrop-filter trap: lens element placed inside .lg-refract-shell
  if (/<[^>]*class\s*=\s*["'][^"']*lg-refract-shell[^"']*["'][^>]*>[\s\S]{0,400}(?:lg-lens|lg-active-pill|apple-slider-thumb|apple-switch-knob)/i.test(src)) {
    errors.push(`[NESTED_BACKDROP_FILTER_TRAP] Interactive lens is nested inside .lg-refract-shell; Chromium truncates nested backdrop-filter — place lens as a sibling above .lg-items/.lg-track`);
  }
  if (errors.length) {
    totalErrors += errors.length;
    console.error(`\nFAIL ${file}:`);
    errors.forEach((e) => console.error(`  - ${e}`));
  } else {
    console.log(`PASS ${file}`);
  }
}
process.exit(totalErrors ? 1 : 0);
