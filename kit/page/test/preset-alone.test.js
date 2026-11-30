// @ts-nocheck: the fixture Grammar is built at run time, so its builder chains are untyped.
// What an example run alone is allowed that a workbench file is not: a required value input with no wire reads its
// seam type's zero, with a warning (S113), and a Program whose name no part may have plays as a part with a safe one,
// with a warning (H017). The fixture is a thermostat, which is no game and no founding example.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, replay } from "../../run/index.js";
import { data, name, program, defineRuntime } from "../../define/index.js";
import { layout, typeface } from "../../define/fixtures/families.js";
import { tiny } from "../../run/test/helpers.js";
import { workbench, composedOf } from "../../workbench/index.js";
import { examplePreset, runTests, PAGE_CODES } from "../index.js";

const PARAM = { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" };

/** A thermostat that keeps what its inputs read, and counts its target and what its lambdas give. */
function thermo(target = { seam: "f64", required: true }, more = {}) {
  return tiny("thermo", {
    state: { seen: "str", k: "f64", t: "f64" },
    ports: { in: { target, ...more }, out: {} },
    slots: { param: PARAM, other: { kind: "decl", args: [program("part")] } },
  }, {
    clock: () => ({ tick: 1 / 4 }),
    init: () => ({ seen: "", k: 0, t: 0 }),
    step: (s, ctx) => ({ seen: JSON.stringify(ctx.inputs), k: ctx.kernels["k#0"] ? ctx.kernels["k#0"]() : -1, t: s.t + ctx.dt * (ctx.params.speed ?? 1) }),
  });
}
const codes = (ds) => ds.map((d) => [d.code, d.severity]);
const chain = (W, n = "t") => /** @type {any} */ (W.grammar(n));
const alone = (W, fn) => examplePreset("thermo", fn ?? (() => chain(W)));

test("an unfed required value input is a warning, and the part reads its seam type's zero", () => {
  const W = thermo();
  const p = alone(W);
  assert.deepEqual(codes(p.diagnostics), [["S113", "warning"]]);
  assert.match(p.diagnostics[0].message, /t\.in\.target \(f64\) has no wire.*reads 0/);
  assert.match(p.diagnostics[0].tip, /\.wire\(<part>\.out\.<port>, t\.in\.target\)/);
  assert.equal(p.composed.alone, true);
  const run = createRun(p.composed, { runtimes: [W.runtime], build: p.build });
  run.runUntil(0.5);
  assert.deepEqual(run.diagnostics, []);
  assert.equal(JSON.parse(run.state("t").seen).target, 0);
});

test("each seam type with a zero reads it: a point, a record, a list", () => {
  for (const [seam, type, zero] of [["point2@px", "v2", [0, 0]], ["{ on: bool, at: str }", undefined, { on: false, at: "" }], ["list<f64, 4>", undefined, []]]) {
    const W = thermo({ seam, required: true, ...(type ? { type } : {}) });
    const p = alone(W);
    assert.deepEqual(codes(p.diagnostics), [["S113", "warning"]], seam);
    const run = createRun(p.composed, { runtimes: [W.runtime], build: p.build });
    run.runUntil(0.5);
    assert.deepEqual(JSON.parse(run.state("t").seen).target, zero, seam);
  }
});

test("a seam type with no zero (an enum) still refuses, and says what to do", () => {
  const W = thermo({ seam: "'heat' | 'cool'", required: true });
  const p = alone(W);
  assert.deepEqual(codes(p.diagnostics), [["S113", "error"]]);
  assert.equal(p.composed, null);
  assert.match(p.diagnostics[0].message, /no zero/);
  assert.match(p.diagnostics[0].tip, /default/);
});

test("a workbench file still refuses an unfed required input with S113, and its composed record is not an example's", () => {
  const W = thermo();
  const ds = workbench("w").part(chain(W)).show("state").check();
  assert.deepEqual(codes(ds), [["S113", "error"]]);
  const fed = thermo({ seam: "f64", default: 4 });
  const composed = composedOf(workbench("w").part(chain(fed)).show("state").build()).composed;
  assert.equal(composed.alone, undefined);
});

test("param edits, rewind and replay work on an example with an unfed required input", () => {
  const W = thermo();
  const fn = ($) => chain(W).param("n", { value: 3, min: 1, max: 9 }).param("speed", { value: 1, min: 0, max: 4 }).size($.n);
  const p = alone(W, fn);
  const run = createRun(p.composed, { runtimes: [W.runtime], build: p.build });
  run.runUntil(0.25);
  const early = run.state("t");
  run.runUntil(0.5);
  run.input({ kind: "param", part: "t", name: "n", value: 5 });
  run.input({ kind: "param", part: "t", name: "speed", value: 2 });
  run.runUntil(1);
  assert.deepEqual(run.diagnostics, []);
  assert.equal(JSON.parse(run.state("t").seen).target, 0, "the rebuilt part still reads the zero");
  assert.deepEqual(replay(p.composed, { runtimes: [W.runtime], build: p.build }, run.record()).diagnostics, []);
  // behind the edits, as the part was before them (a rewind drops what was logged after it)
  run.rewind(0.25);
  assert.equal(JSON.parse(run.state("t").seen).target, 0);
  assert.deepEqual(run.state("t"), early);
  run.runUntil(1);
  assert.deepEqual(run.diagnostics, []);
  assert.equal(JSON.parse(run.state("t").seen).target, 0);
  assert.deepEqual(replay(p.composed, { runtimes: [W.runtime], build: p.build }, run.record()).diagnostics, []);
});

test("a rebuild that adds a required member of an input family to an example run alone reads its zero", () => {
  const Face = typeface(), Layout = layout();
  const step = (s, ctx) => ({ t: Object.keys(ctx.inputs.height).length, level: Object.values(ctx.inputs.height).reduce((a, b) => a + b, 1) });
  const runtime = defineRuntime(Layout, { clock: () => ({ tick: 1 / 4 }), init: () => ({ t: 0, level: 0 }), step, events: { in: { glyphs: 4 } } });
  const sheet = (...faces) => faces.reduce((b, f) => b.face(Face(f)), Layout("sheet"));
  const p = examplePreset("layout", () => sheet("serif"));
  assert.deepEqual(codes(p.diagnostics), [["S113", "warning"]]);
  const run = createRun(p.composed, { runtimes: [runtime] });
  run.input({ kind: "rebuild", part: "sheet", T: 0.5, record: sheet("serif", "mono").build() });
  run.runUntil(1);
  assert.deepEqual(run.builds[0].diagnostics ?? [], []);
  assert.deepEqual(run.state("sheet"), { t: 2, level: 1 });
});

for (const [own, safe] of [["page", "page_part"], ["state", "state_part"], ["text", "text_part"], ["editor", "editor_part"], ["boiler-room", "boiler_room"], ["2nd", "_2nd"]]) {
  test(`a Program named ${own} plays as the part ${safe}, with a warning that suggests the rename`, () => {
    const W = thermo({ seam: "f64", default: 4 });
    const p = alone(W, () => chain(W, own).size(1).k("() => 7"));
    assert.deepEqual(codes(p.diagnostics), [["H017", "warning"]]);
    assert.match(p.diagnostics[0].message, new RegExp(`'${own}'.*'${safe}'`));
    assert.match(p.diagnostics[0].tip, new RegExp(`rename the Program: thermo\\("${safe}"\\)`));
    assert.ok(p.diagnostics[0].loc, "placed at the Program's opening");
    assert.deepEqual(p.composed.parts.map((x) => x.name), [safe]);
    assert.equal(p.composed.show, safe);
    assert.equal(p.composed.parts[0].record.name, own, "the record is the Program's own");
    const run = createRun(p.composed, { runtimes: [W.runtime], build: p.build });
    run.runUntil(0.5);
    assert.deepEqual(run.diagnostics, []);
    assert.equal(run.state(safe).k, 7, "the part's own lambda is still there by slot name alone");
  });
}

test("a safe name is none that a Program it holds has, and a name that is fine is kept with no warning", () => {
  const W = thermo({ seam: "f64", default: 4 });
  const held = alone(W, () => chain(W, "page").other(chain(W, "page_part")));
  assert.deepEqual(held.composed.parts.map((x) => x.name), ["page_part_part"]);
  const fine = alone(W, () => chain(W, "boiler_room"));
  assert.deepEqual(fine.diagnostics, []);
  assert.deepEqual(fine.composed.parts.map((x) => x.name), ["boiler_room"]);
  assert.equal(fine.composed.parts[0].program, undefined);
});

test("H017 is a page code", () => {
  assert.ok(Object.hasOwn(PAGE_CODES, "H017"));
});

test("a manifest test of an example with an unfed required input and a reserved name runs", async () => {
  const W = thermo();
  const loaded = { name: "thermo", content: "c", dialect: W.grammar.dialect, grammar: W.grammar, ui: null, runtime: W.runtime, examples: ["e.js"], refusals: [], tests: [{ name: "reads-zero", example: "e.js", inputs: [], expect: [{ at: 0.5, state: { seen: "{\"target\":0,\"$rev\":{\"target\":null}}" } }] }], foreign: [], data: {}, diagnostics: [] };
  const r = await runTests(loaded, { importModule: async () => ({ default: () => chain(W, "page") }) });
  assert.deepEqual(r.diagnostics, []);
});
