// @ts-nocheck: UI lambdas name state the Dialect declares, which TypeScript cannot see.
// Grips and the tile components that name a Control, a param or an action (project/2026-11-27-controls-draft.md,
// requirements 7 and 9; build plan groups 7 and 9), on a lens bench whose state lists the surfaces a Grip drags. A
// Grip stands on a framed view. Requirement 5, the kit's own pointer, went when a package's picture became a view.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineUI, DefinitionError } from "../index.js";
import { lens, synth } from "../fixtures/controls-dialects.js";
/** A view of the lens in its pixel frame: what a Grip stands on. */
const BENCH = { element: "lens-bench", module: "./lens-bench.js", frame: "px" };
/** @param {unknown} decl @param {any} [builder] */
function refused(decl, builder = lens()) {
  try { defineUI(builder, /** @type {any} */ (decl)); return []; } catch (e) {
    assert.ok(e instanceof DefinitionError, String(e));
    return e.diagnostics;
  }
}
const codes = (/** @type {unknown} */ decl, /** @type {any} */ b) => refused(decl, b).map((d) => d.code);

const item = { each: "grips", kind: "length", at: (g) => [g.x, g.y], axis: (g) => [g.dx, g.dy], to: (g) => g.target, label: "radius" };

test("7. Grips build with and without each; U018 refuses each malformed one; at lower, L003 for a misfit at or to", () => {
  const ui = defineUI(lens(), { views: { bench: BENCH }, grips: { radius: item, focus: { kind: "translate", at: (s) => [s.t, 0], to: () => "param.focus" } } });
  assert.deepEqual(Object.keys(ui.grips), ["radius", "focus"]);
  const record = lens()("b").surface({ radius: 10, gap: 1 }).build();
  assert.deepEqual(ui.lower(record).diagnostics, []);
  const g = (/** @type {Record<string, unknown>} */ o, views = { bench: BENCH }) => ({ views, grips: { g: { ...item, ...o } } });
  const cases = [
    ["no view with a frame", g({}, null)],
    ["each not a state list", g({ each: "t" })],
    ["each naming nothing", g({ each: "grip" })],
    ["an unknown kind", g({ kind: "slide" })],
    ["length without axis", g({ axis: undefined })],
    ["rotate without center", g({ kind: "rotate", axis: undefined })],
    ["scale without center", g({ kind: "scale", axis: undefined })],
    ["an unknown key", g({ min: 0 })],
  ];
  for (const [label, decl] of cases) {
    const d = /** @type {any} */ (decl);
    if (d.grips.g.axis === undefined) delete d.grips.g.axis;
    if (d.views === null) delete d.views;
    assert.deepEqual(codes(d), ["U018"], label);
  }
  const lowered = (/** @type {Record<string, unknown>} */ o) => defineUI(lens(), g(o)).lower(record).diagnostics.map((d) => d.code);
  assert.ok(lowered({ at: (g) => g.x }).includes("L003"), "at gives a number, not a point");
  assert.ok(lowered({ to: (g) => g.x }).includes("L003"), "to gives a number, not a str");
});

test("9. components: control and action (U020), param (U020 at lower)", () => {
  const t = (/** @type {Record<string, unknown>} */ c, extra = {}) => ({ ...extra, tiles: { t: { title: "T", place: { tabWith: "stage" }, body: [c] } } });
  const controls = { controls: { word: { kind: "text", value: "" } } };
  assert.deepEqual(codes(t({ kind: "control", control: "word" }, controls)), []);
  assert.deepEqual(codes(t({ kind: "control", control: "wrod" }, controls)), ["U020"]);
  assert.deepEqual(codes(t({ kind: "action", action: "export" })), ["U020"]);
  assert.deepEqual(codes(t({ kind: "row", items: [{ kind: "control", control: "word" }, { kind: "param", param: "focus" }] }, controls)), []);
  const withParam = defineUI(synth(), { tiles: { t: { title: "T", place: { splitBelow: "stage" }, body: [{ kind: "param", param: "gain" }, { kind: "param", param: "detune" }] } } });
  const record = synth()("s").param("gain", { value: 1 }).build();
  const ds = withParam.lower(record).diagnostics.filter((d) => d.code === "U020");
  assert.equal(ds.length, 1);
  assert.match(ds[0].message, /detune/);
});
