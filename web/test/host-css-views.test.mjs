// A view's static rules live in host.css: the light paper (the retired JS view module's paper.js, ported), and the two rules the
// frame rule needs. The core's landing writes `wb-layer` and `wb-upright`; these are what they mean.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const css = readFileSync(new URL("../host.css", import.meta.url), "utf8");

test("a view's paper is light in both themes and has no specificity, so a view's own rule wins", () => {
  const rule = css.match(/:where\(\.wb-view\)\s*\{([^}]*)\}/);
  assert.ok(rule, "a :where(.wb-view) rule");
  assert.match(rule[1], /color-scheme:\s*light/);
  assert.match(rule[1], /background:\s*#fff/);
  assert.match(rule[1], /color:\s*#1a1a1a/);
});

test("a framed view's geometry keeps its strokes in pixels, and a lifted element can be flipped back", () => {
  assert.match(css, /\.wb-view svg\[wb-layer="frame"\] \*\s*\{[^}]*vector-effect:\s*non-scaling-stroke/);
  assert.match(css, /\.wb-view \.wb-upright\s*\{[^}]*scale\(var\(--wb-flip-x, 1\), var\(--wb-flip-y, 1\)\)/);
});

test("a Grip's cursor follows its axis, and a held Grip shows a ring that reads on the light paper and the dark page", () => {
  assert.match(css, /\[wb-grip="horizontal"\]\s*\{[^}]*cursor:\s*ew-resize/);
  assert.match(css, /\[wb-grip="vertical"\]\s*\{[^}]*cursor:\s*ns-resize/);
  assert.match(css, /\[wb-grip="free"\]\s*\{[^}]*cursor:\s*move/);
  const held = css.match(/\[wb-grip-held\]\s*\{([^}]*)\}/);
  assert.ok(held, "a [wb-grip-held] rule");
  assert.match(held[1], /stroke-width/);
  assert.match(held[1], /outline|drop-shadow/);
  assert.ok(css.indexOf('[wb-grip="free"]') < css.indexOf("[wb-disabled]"), "a disabled Grip's not-allowed cursor comes later and wins");
});

test("the dark theme does not reach a view's paper", () => {
  const dark = css.slice(css.indexOf("prefers-color-scheme: dark"));
  assert.ok(!/wb-view/.test(dark.slice(0, dark.indexOf("}}") + 2)), "no theme rule names the view");
});

test("a view's box keeps the frame's 2 : 1 only for a framed (svg) view; an HTML view sizes to its content", () => {
  const base = css.match(/\.wb-view-pane \.wb-view\s*\{([^}]*)\}/);
  assert.ok(base, "a rule for a view in its pane");
  assert.ok(!/aspect-ratio/.test(base[1]), "the plain view box has no fixed aspect");
  assert.match(css, /\.wb-view-pane \.wb-view:has\(svg\[wb-layer="frame"\]\)\s*\{[^}]*aspect-ratio:\s*2 \/ 1/);
});

test("tabs that do not fit one row wrap, so no scrollbar can cover or cut a title", () => {
  const tabs = css.match(/\.wb-tabs\s*\{([^}]*)\}/);
  assert.ok(tabs, "a .wb-tabs rule");
  assert.match(tabs[1], /flex-wrap:\s*wrap/);
  // a classic bar takes 13 px of the strip's 30 and clipped the labels at first paint
  assert.doesNotMatch(tabs[1], /overflow-x:\s*(auto|scroll)/);
  assert.doesNotMatch(tabs[1], /scrollbar-width/);
  const tab = css.match(/\.wb-tab\s*\{([^}]*)\}/);
  assert.match(tab[1], /flex:\s*none/);
});

test("a framed view's box is centered in a taller pane, not left empty below", () => {
  const rule = css.match(/\.wb-view-pane > \.wb-bench-pane:has\([^)]*svg\[wb-layer="frame"\]\)\s*\{([^}]*)\}/);
  assert.ok(rule, "a rule for the wrapper of a framed view");
  assert.match(rule[1], /align-content:\s*center/);
});
