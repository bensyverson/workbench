// @ts-nocheck: the fixture Grammars are built at run time, so their builder chains are untyped.
// When a build-time param edit is judged (issue 8hm9AK, the verification of 55dc6b8): the seeded sweep of
// param-judge-walk.js on a tick clock, on display frames and with no param wire (a longer one is
// prerelease/param-judge.prerelease.js), and the cases the verification found by hand.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, RunError, replay } from "../index.js";
import { run as runProgram } from "../../define/index.js";
import { workbench } from "../../workbench/index.js";
import { tiny, composedFrom } from "./helpers.js";
import { greenhouse, walk, PARAM } from "./param-judge-walk.js";

test("a build-time edit is judged when it is logged only when the log would apply it under what stands then: a seeded sweep on a tick clock, on display frames and with no param wire", () => {
  const counts = { refused: 0, taken: 0 };
  for (const clock of ["tick", "frame", "alone"]) {
    for (let seed = 1; seed <= 24; seed++) { const c = walk(clock, seed, 14); counts.refused += c.refused; counts.taken += c.taken; }
  }
  // the sweep is not vacuous: both answers happen
  assert.ok(counts.refused > 20 && counts.taken > 60, JSON.stringify(counts));
});

const isRefusal = (code) => (e) => e instanceof RunError && e.diagnostics.length === 1 && e.diagnostics[0].code === code;

// Found verifying 55dc6b8: its rule for a display run asked whether the run is waiting on its next frame, and a frame
// logged ahead of T (a hand-written log, a host that logs one) means it is not, though every frame the run logs on
// its way to the stamp is still an instant before it. So an edit stamped between T and that frame was built under
// the params of now and refused.
test("a display run with a frame logged ahead does not refuse an edit stamped before that frame which the frames on the way make buildable", () => {
  const g = greenhouse("frame");
  const edit = { kind: "param", part: "vent", name: "bore", value: 4 };
  const live = createRun(g.composed, { ...g.options, inputs: [{ kind: "frame", T: 0.3 }] });
  live.runUntil(0.1);
  assert.deepEqual(live.params("vent"), { level: 0, bore: 1, gain: 1 }, "a bore of 4 does not build at this level");
  assert.equal(live.nextInstant() !== null, true, "not waiting on a frame: one is logged ahead");
  assert.equal(live.refusal({ ...edit, T: 0.15 }), null, "frames come before 0.15, and the wire sets the level at each");
  assert.doesNotThrow(() => live.input({ ...edit, T: 0.15 }));
  live.runUntil(0.2);
  assert.equal(live.params("vent").bore, 4);
  assert.equal(live.state("vent").built, 40);
  assert.deepEqual(live.diagnostics, []);
  assert.equal(replay(g.composed, g.options, live.record()).ok, true);
  // what must still be refused: one put in force at once, under the level of now
  const atOnce = createRun(g.composed, { ...g.options, inputs: [{ kind: "frame", T: 0.3 }] }).runUntil(0.1);
  const logged = JSON.stringify(atOnce.log);
  assert.equal(atOnce.refusal(edit)?.diagnostics[0].code, "N017");
  assert.throws(() => atOnce.inputNow(edit), isRefusal("N017"));
  assert.equal(JSON.stringify(atOnce.log), logged);
});

// Found verifying 55dc6b8, and older than it: the rule asked the next instant as the parts stand now. A rebuild
// waiting in the log that restarts a stopped producer makes instants the question cannot see, at each of which the
// producer's param wire sets the part's params.
test("a rebuild waiting in the log that restarts a stopped producer puts the build off: its instants come before the edit, and its param wire sets the part's params at each", () => {
  const S = tiny("probe", { state: { n: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "n" } } } },
    { clock: () => ({ tick: 1 / 10 }), init: (r) => { if (r.size === 13) throw new Error("a probe of size 13 does not start"); return { n: 0 }; }, step: (s) => ({ n: s.n + 1 }) });
  const V = tiny("flap", { state: { built: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { param: PARAM } },
    { clock: () => ({ demand: true }), init: (r) => ({ built: r.size ?? -1 }), step: (s) => s });
  const program = ($) => V.grammar("flap").param("level", { value: 0, min: 0, max: 99 }).param("bore", { value: 1, min: 1, max: 9 }).size($.bore * 10);
  const probe = S.grammar("probe").size(13), flap = program({ level: 0, bore: 1 });
  const runtimes = [S.runtime, V.runtime];
  const composed0 = composedFrom(workbench("vents").part(probe).part(flap).wire(probe.out.v, flap.param.level).show("state"));
  const build = (_part, values) => {
    if (values.bore === 4 && values.level < 2) throw new Error("a bore of 4 builds only from level 2");
    return runProgram(program, { values }).record;
  };
  const composed = { ...composed0, parts: composed0.parts.map((p) => (p.name === "flap" ? { ...p, record: build("flap", {}) } : p)) };
  const options = { runtimes, build, checkpointEvery: 0.1 };
  const edit = { kind: "param", part: "flap", name: "bore", value: 4 };
  const live = createRun(composed, options);
  live.runUntil(0.5);
  assert.equal(live.snapshot("probe").state, null, "the probe did not start");
  live.input({ kind: "rebuild", part: "probe", record: composedFrom(workbench("one").part(S.grammar("probe").size(1)).show("state")).parts[0].record, T: 0.6 });
  assert.equal(live.refusal({ ...edit, T: 0.85 }), null, "the probe restarts at 0.6 and the wire sets the level at each of its instants before 0.85");
  assert.doesNotThrow(() => live.input({ ...edit, T: 0.85 }));
  live.runUntil(1);
  assert.equal(live.params("flap").bore, 4);
  assert.equal(live.state("flap").built, 40);
  assert.deepEqual(live.diagnostics.filter((d) => d.code === "N017"), []);
  assert.equal(replay(composed, options, live.record()).ok, true);
  // what must still be refused: the same edit with no rebuild waiting, when no instant can come before it
  const still = createRun(composed, options).runUntil(0.5);
  assert.throws(() => still.input({ ...edit, T: 0.85 }), isRefusal("N017"));
});

// The trial an edit was started on when it was logged is the build only while nothing has changed since. A mixer that
// steps on demand draws from its seeded stream at each batch it takes; an edit of its `ratio` (read at build time)
// stamped ahead is started when it is logged, since no instant stands before it, and then a batch logged later with
// an earlier stamp makes one. The rebuild starts again from the stream as it stands then, as a replay's does.
test("the trial an edit was started on when it was logged is not committed once an instant has run since: the rebuild starts again, as a replay's does", () => {
  const M = tiny("mixer", { state: { built: "f64", drawn: "f64", got: "f64" }, inputs: false, ports: { out: {}, in: { batch: { seam: "Event<{ n: f64 }>" } } }, slots: { param: PARAM } }, {
    clock: () => ({ demand: true }),
    init: (r, ctx) => ({ built: r.size ?? -1, drawn: ctx.rng(), got: 0 }),
    step: (s, ctx) => (ctx.inputs.batch.length ? { built: s.built, drawn: ctx.rng(), got: s.got + ctx.inputs.batch.length } : s),
    events: { in: { batch: 8 } },
  });
  const program = ($) => M.grammar("mixer").param("ratio", { value: 1, min: 1, max: 9 }).size($.ratio * 10);
  const c = composedFrom(workbench("line").part(program({ ratio: 1 })).show("state"));
  const build = (_part, values) => runProgram(program, { values }).record;
  const composed = { ...c, parts: [{ ...c.parts[0], record: build("mixer", {}) }] };
  const options = { runtimes: [M.runtime], build, checkpointEvery: 0.1 };
  const batch = (T, n) => ({ kind: "in", part: "mixer", name: "batch", value: { n }, T });
  const live = createRun(composed, options);
  live.runUntil(0.5);
  live.input({ kind: "param", part: "mixer", name: "ratio", value: 4, T: 0.7 });
  live.input(batch(0.6, 1));
  live.runUntil(1);
  assert.equal(live.state("mixer").built, 40);
  live.input(batch(1.2, 2));
  live.runUntil(1.5);
  const r = replay(composed, options, JSON.parse(JSON.stringify(live.record())));
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
  assert.deepEqual(r.run.state("mixer"), live.state("mixer"));
  // and when nothing has changed since, the trial is the build: init ran once for the edit
  let inits = 0;
  const M2 = tiny("mixer", { state: { built: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { param: PARAM } },
    { clock: () => ({ tick: 1 / 4 }), init: (r) => { inits++; return { built: r.size ?? -1 }; }, step: (s) => s });
  const program2 = ($) => M2.grammar("mixer").param("ratio", { value: 1, min: 1, max: 9 }).size($.ratio * 10);
  const c2 = composedFrom(workbench("line").part(program2({ ratio: 1 })).show("state"));
  const build2 = (_part, values) => runProgram(program2, { values }).record;
  const once = createRun({ ...c2, parts: [{ ...c2.parts[0], record: build2("mixer", {}) }] }, { runtimes: [M2.runtime], build: build2 });
  once.runUntil(0.5);
  inits = 0;
  once.inputNow({ kind: "param", part: "mixer", name: "ratio", value: 4 });
  assert.equal(once.state("mixer").built, 40);
  assert.equal(inits, 1, "started once: the trial made as it was logged is what was put in force");
});
