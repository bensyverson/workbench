// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// The Controls each view may play, computed once in kit/compose and carried by the composed record as `viewControls`
// (the workbench-as-a-Dialect spike, Rulings 1; issue 0LzVlH): by view, each Control the view's part's UI declares,
// mapped to the page Control it plays, or to null when no wire carries it to the part. A host reads this and derives
// nothing. The serve-beyond case is an FM synth with two voices of ONE package whose knobs are independent: each
// voice's face reaches that voice's own Controls, and a shared one only over a wire to its own voice.
import { test } from "node:test";
import assert from "node:assert/strict";
import { compose, page, split } from "../index.js";
import { defineUI, list } from "../../define/index.js";
import { tiny } from "../../run/test/helpers.js";

const NUMBER = "Event<{ value: f64 }>";
/** The voice package: a shared `depth` and `tag`, a keyed `ratio` (one knob per operator), a `cutoff` on a param (part-local), two views. */
function voice() {
  const t = tiny("voice", {
    state: { got: list("f64", 100) }, inputs: false,
    ports: { in: { depth: { seam: NUMBER }, tag: { seam: "Event<{ value: str }>" }, ratio: { seam: "Event<{ key: str, value: f64 }>" } } },
  }, { clock: () => ({ tick: 1 / 30 }), init: () => ({ got: [] }), events: { in: { depth: 8, tag: 8, ratio: 8 } }, step: (s) => s });
  const ui = defineUI(t.grammar, {
    views: { face: { element: "voice-face", module: "./face.js" }, scope: { element: "voice-scope", module: "./scope.js" } },
    controls: {
      depth: { kind: "number", min: 0, max: 10, value: 0 },
      tag: { kind: "text", max: 4 },
      ratio: { kind: "number", min: 0.25, max: 16, value: 1, each: () => [{ key: "a" }, { key: "b" }] },
      cutoff: { kind: "number", min: 20, max: 2000, value: 440, to: "param.cutoff" },
    },
  });
  return { ...t, pkg: { name: "voice", ui } };
}
/** A meter: a package with a view and no Controls. */
function meter() {
  const t = tiny("meter", { state: { n: "f64" }, inputs: false, ports: { in: {}, out: {} } }, { clock: () => ({ demand: true }), init: () => ({ n: 0 }), step: (s) => s });
  return { ...t, pkg: { name: "meter", ui: defineUI(t.grammar, { views: { dial: { element: "meter-dial", module: "./dial.js" } } }) } };
}
function duo(wire) {
  const V = voice(), M = meter();
  const a = V.grammar("a").param("cutoff", { value: 440 }), b = V.grammar("b").param("cutoff", { value: 880 }), m = M.grammar("m");
  const c = compose("duo").part(a).part(b).part(m);
  wire(c, a, b);
  const options = { packages: [V.pkg, M.pkg], runtimes: [V.runtime, M.runtime] };
  return { c, a, b, m, options, build: () => c.build(options) };
}

test("two voices of one package: each view's Controls are its own voice's, a shared one only where a wire carries it", () => {
  const d = duo((c, a, b) => c.wire(page.out.depth, a.in.depth).wire(page.out.ratio, a.in.ratio).wire(page.out.ratio, b.in.ratio));
  const own = (p, depth) => ({ depth, tag: null, ratio: `${p}.ratio`, cutoff: `${p}.cutoff` });
  assert.deepEqual(d.build().viewControls, {
    "a.view.face": own("a", "depth"), "a.view.scope": own("a", "depth"),
    "b.view.face": own("b", null), "b.view.scope": own("b", null),
    "m.view.dial": {},
  });
});

test("the shared Control wired to both voices is one Control, reachable from either's views", () => {
  const d = duo((c, a, b) => c.wire(page.out.depth, a.in.depth).wire(page.out.depth, b.in.depth));
  const vc = d.build().viewControls;
  assert.equal(vc["a.view.face"].depth, "depth");
  assert.equal(vc["b.view.face"].depth, "depth");
});

test("a keyed Control no wire carries is not playable (null); a part-local one (with to) needs no wire", () => {
  const d = duo((c, a) => c.wire(page.out.ratio, a.in.ratio));
  const vc = d.build().viewControls;
  assert.deepEqual([vc["a.view.face"].ratio, vc["b.view.face"].ratio], ["a.ratio", null]);
  assert.deepEqual([vc["a.view.face"].cutoff, vc["b.view.face"].cutoff], ["a.cutoff", "b.cutoff"]);
});

test("every view a part's UI declares is listed, placed by the layout or not, and the page and a layer have none", () => {
  const d = duo((c, a) => c.wire(page.out.depth, a.in.depth));
  d.c.show(split("row", [1, 1], d.a.view.face, d.b.view.face));
  assert.deepEqual(Object.keys(d.build().viewControls), ["a.view.face", "a.view.scope", "b.view.face", "b.view.scope", "m.view.dial"]);
});

test("a composition given no packages knows no views: an empty table, never a missing one", () => {
  const V = voice();
  const a = V.grammar("a").param("cutoff", { value: 440 });
  assert.deepEqual(compose("solo").part(a).build().viewControls, {});
  assert.deepEqual(compose("solo").part(a).build({ packages: [V.pkg] }).viewControls, { "a.view.face": { depth: null, tag: null, ratio: null, cutoff: "a.cutoff" }, "a.view.scope": { depth: null, tag: null, ratio: null, cutoff: "a.cutoff" } });
});

test("the table is data: it survives JSON, and a name such as __proto__ is never a key the lookup can be fooled by", () => {
  const d = duo((c, a) => c.wire(page.out.depth, a.in.depth));
  const vc = d.build().viewControls;
  assert.deepEqual(JSON.parse(JSON.stringify(vc)), vc);
  assert.equal(Object.hasOwn(vc["a.view.face"], "constructor"), false);
});
