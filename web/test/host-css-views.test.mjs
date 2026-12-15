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

test("a uniform frame's box fills its pane instead of keeping the 2 : 1, in a bare pane and in a wrapped one (leaf yhCfpP)", () => {
  // the 2 : 1 box is a stretched frame's; a uniform frame fits its own proportions inside the box (`wb-fit="uniform"` on its root), so a
  // box of 2 : 1 left a 160 by 144 screen 260 px tall in a 606 px pane. The percent height is definite only in a pane with a height.
  const own = css.match(/\.wb-view-pane \.wb-view:has\(svg\[wb-fit="uniform"\]\)\s*\{([^}]*)\}/);
  assert.ok(own, "a rule for the box of a uniform frame");
  assert.match(own[1], /height:\s*100%/);
  assert.ok(css.indexOf(own[0]) > css.indexOf('.wb-view:has(svg[wb-layer="frame"]) { aspect-ratio'), "after the 2 : 1 rule, so it wins");
  // in a wrapper (a composed page's pane) the grid's row and column must be definite for the percent to resolve, and must not grow with the box
  const wrapped = css.match(/\.wb-view-pane > \.wb-bench-pane:has\(> \.wb-view svg\[wb-fit="uniform"\]\)\s*\{([^}]*)\}/);
  assert.ok(wrapped, "a rule for the wrapper of a uniform frame");
  assert.match(wrapped[1], /grid-template:\s*minmax\(0, 1fr\) \/ minmax\(0, 1fr\)/);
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

test("a narrow pane stacks the controls form instead of letting its grid overflow the pane", () => {
  const pane = css.match(/\.wb-view-pane\s*\{([^}]*)\}/);
  assert.ok(pane, "a .wb-view-pane rule");
  assert.match(pane[1], /container-type:\s*inline-size/, "the pane asks the container for its own width");
  const form = css.match(/\.wb-form\s*\{([^}]*)\}/);
  assert.ok(form, "a .wb-form rule");
  // a fixed 14em value track beside a 5em control floor makes the grid wider than a narrow
  // pane, and the value column lands past the window (the digits look empty)
  assert.match(form[1], /minmax\(min-content,\s*14em\)/, "the value track shrinks below 14em but never below its digits and unit");
  // the shrunk track must not squeeze the digits to a sliver: the field keeps a floor, the auto
  // checkbox opts out (leaf 86pa83: a 14 px field clipped its digits inside its padding)
  const val = css.match(/\.wb-val input\s*\{([^}]*)\}/);
  assert.ok(val, "a .wb-val input rule");
  assert.match(val[1], /min-width:\s*3em/, "the digits keep a floor in a shrunk value track");
  const auto = css.match(/\.wb-val \.wb-auto input\s*\{([^}]*)\}/);
  assert.ok(auto, "a .wb-auto input rule");
  assert.match(auto[1], /min-width:\s*0/, "the auto checkbox opts out of the digit floor");
  // px, not em: an em in a container query is the pane's font (14 px), not the form's 13 px. Measured
  // (leaf 86pa83): three tracks overflow a pane of 260 px or less and fit at 340 px or more.
  const narrow = css.match(/@container\s*\(max-width:\s*(\d+)px\)\s*\{([^]*?)\n\}/);
  assert.ok(narrow, "a container query for the narrow pane");
  const at = Number(narrow[1]);
  assert.ok(at >= 270 && at <= 330, `the stacking line sits between the measured fit (340) and overflow (260) panes, got ${at}`);
  const block = narrow[2];
  assert.match(block, /\.wb-form\s*\{[^}]*grid-template-columns:\s*minmax\(0,\s*1fr\)/, "a narrow pane stacks the form to one column");
  assert.match(block, /\.wb-ctl\.wb-wide\s*\{[^}]*grid-column:\s*auto/, "a wide control row leaves the three-column span");
  // stacked, a row of unit + digits + auto checkbox shares one line: the digits get squeezed to a
  // sliver that scrolls inside itself (leaf 86pa83)
  assert.match(block, /\.wb-val\s*\{[^}]*flex-wrap:\s*wrap/, "the value row wraps instead of squeezing");
  assert.match(block, /\.wb-val input\s*\{[^}]*min-width:\s*5em/, "the value field keeps a floor for its digits");
});
