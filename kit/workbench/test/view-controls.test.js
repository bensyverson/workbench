// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// The Controls each view may play, carried by the composed record as `viewControls`: by view, each Control the view's
// part's UI declares, mapped to the page Control it plays, or to null when no wire carries it to the part. A host
// reads this and derives nothing. The parts are an FM synth with two voices of ONE package whose knobs are
// independent, and a meter.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineUI, list } from "../../define/index.js";
import { tiny } from "../../run/test/helpers.js";
import { composedOf, page } from "../index.js";
import { workbench, tiny as bare } from "./helpers.js";

const NUMBER = "Event<{ value: f64 }>";
/** The voice package: a shared `depth` and `tag`, a keyed `ratio` (one knob per operator), a `cutoff` on a param (part-local), two views. */
function voice() {
  const t = tiny("voice", {
    state: { got: list("f64", 100) }, inputs: false,
    ports: { in: { depth: { seam: NUMBER }, tag: { seam: "Event<{ value: str }>" }, ratio: { seam: "Event<{ key: str, value: f64 }>" } } },
  }, { clock: () => ({ tick: 1 / 30 }), init: () => ({ got: [] }), events: { in: { depth: 8, tag: 8, ratio: 8 } }, step: (s) => s });
  defineUI(t.grammar, {
    views: { face: { element: "voice-face", module: "./face.js" }, scope: { element: "voice-scope", module: "./scope.js" } },
    controls: {
      depth: { kind: "number", min: 0, max: 10, value: 0 },
      tag: { kind: "text", max: 4 },
      ratio: { kind: "number", min: 0.25, max: 16, value: 1, each: () => [{ key: "a" }, { key: "b" }] },
      cutoff: { kind: "number", min: 20, max: 2000, value: 440, to: "param.cutoff" },
    },
  });
  return t.grammar;
}
/** A meter: a package with a view and no Controls. */
function meter() {
  const t = tiny("meter", { state: { n: "f64" }, inputs: false, ports: { in: {}, out: {} } }, { clock: () => ({ demand: true }), init: () => ({ n: 0 }), step: (s) => s });
  defineUI(t.grammar, { views: { dial: { element: "meter-dial", module: "./dial.js" } } });
  return t.grammar;
}
function duo(wire, show = (a) => a) {
  const V = voice(), M = meter();
  const a = V("a").param("cutoff", { value: 440 }), b = V("b").param("cutoff", { value: 880 }), m = M("m");
  const w = wire(workbench("duo").part(a).part(b).part(m), a, b).show(show(a, b));
  return composedOf(w.build()).composed.viewControls;
}

test("two voices of one package: each view's Controls are its own voice's, a shared one only where a wire carries it", () => {
  const vc = duo((w, a, b) => w.wire(page.out.depth, a.in.depth).wire(page.out.ratio, a.in.ratio).wire(page.out.ratio, b.in.ratio));
  const own = (p, depth) => ({ depth, tag: `${p}.tag`, ratio: `${p}.ratio`, cutoff: `${p}.cutoff` });
  assert.deepEqual(vc, {
    "a.view.face": own("a", "depth"), "a.view.scope": own("a", "depth"),
    "b.view.face": own("b", "b.depth"), "b.view.scope": own("b", "b.depth"),
    "m.view.dial": {},
  });
});

test("the shared Control wired to both voices is one Control, reachable from either's views", () => {
  const vc = duo((w, a, b) => w.wire(page.out.depth, a.in.depth).wire(page.out.depth, b.in.depth));
  assert.equal(vc["a.view.face"].depth, "depth");
  assert.equal(vc["b.view.face"].depth, "depth");
});

test("a Control whose input is hidden is not playable (null); a part-local one (with to) needs no wire", () => {
  const vc = duo((w, a, b) => w.hide(b.in.ratio));
  assert.deepEqual([vc["a.view.face"].ratio, vc["b.view.face"].ratio], ["a.ratio", null]);
  assert.deepEqual([vc["a.view.face"].cutoff, vc["b.view.face"].cutoff], ["a.cutoff", "b.cutoff"]);
});

test("every view a part's UI declares is listed, placed by the tree or not, and the page has none", () => {
  const vc = duo((w, a) => w.wire(page.out.depth, a.in.depth), (a, b) => ({ dir: "row", items: [{ share: 1, cell: a.view.face }, { share: 1, cell: b.view.face }] }));
  assert.deepEqual(Object.keys(vc), ["a.view.face", "a.view.scope", "b.view.face", "b.view.scope", "m.view.dial"]);
});

test("a workbench of packages with no UI knows no views: an empty table, never a missing one", () => {
  const a = bare("prod", {})("a");
  assert.deepEqual(composedOf(workbench("solo").part(a).show(a).build()).composed.viewControls, {});
});

test("the table is data: it survives JSON, and a name such as __proto__ is never a key the lookup can be fooled by", () => {
  const vc = duo((w, a) => w.wire(page.out.depth, a.in.depth));
  assert.deepEqual(JSON.parse(JSON.stringify(vc)), vc);
  assert.equal(Object.hasOwn(vc["a.view.face"], "constructor"), false);
});
