// @ts-nocheck: the fixture Grammars are built at run time, so their builder chains are untyped.
// How the inputs of one stamp are ordered against the instant there: they apply one at a time, so what a run makes of
// them is the same whether they were all logged before the first applied (a replay) or each after it (a live run).
// Serves a meter that a sensor's reading drives through a param wire, and a form recomputed only on demand, beside the
// founding examples.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, replay } from "../index.js";
import { workbench } from "../../workbench/index.js";
import { name, data, run as runProgram } from "../../define/index.js";
import { tiny, composedFrom } from "./helpers.js";
import { greenhouse } from "./param-judge-walk.js";
import { assertReplays, stampWalk } from "./stamp-order-walk.js";

const PARAM = { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" };

test("LFvLbI: after a rebuild leaves no clocked part, a second input at the same stamp makes its instant in the replay too", () => {
  const M = tiny("mover", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: (r) => (r.size === 2 ? { demand: true } : { tick: 1 / 10 }), init: () => ({ k: 0 }), step: (s) => ({ k: s.k + 1 }) });
  const program = (size) => M.grammar("m").param("gain", { value: 1 }).size(size);
  const g = { composed: composedFrom(workbench("w").part(program(1)).show("state")), options: { runtimes: [M.runtime] } };
  const run = createRun(g.composed, g.options);
  run.runUntil(0.15);
  run.inputNow({ kind: "rebuild", part: "m", record: program(2).build() });
  run.inputNow({ kind: "param", part: "m", name: "gain", value: 2 });
  assert.deepEqual(run.hashes.map((h) => h.T), ["0", "1/10", "3/20"]);
  assertReplays(g, run, "min", ["m"]);
});

/** A producer whose rebuild moves it to a 1 ms tick, and a consumer that reads the param its output is wired to. */
function wired(consumerClock) {
  const P = tiny("prod", { state: { v: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "v" } }, in: {} } },
    { clock: (r) => ({ tick: r.size === 2 ? 1 / 1000 : 1 / 10 }), init: (r) => ({ v: r.size }), step: (s) => ({ v: s.v + 1 }) });
  const C = tiny("cons", { state: { seen: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { param: PARAM } },
    { clock: () => consumerClock, init: () => ({ seen: 0 }), step: (s, c) => ({ seen: s.seen * 100 + c.params.level }) });
  const runtimes = [P.runtime, C.runtime];
  const p = P.grammar("p").size(1), c = C.grammar("c").param("level", { value: 0, min: 0, max: 99 });
  const composed = composedFrom(workbench("w").part(p).part(c).wire(p.out.v, c.param.level).show("state"));
  return { composed, options: { runtimes, dev: false }, rebuild: { kind: "rebuild", part: "p", record: P.grammar("p").size(2).build() } };
}

for (const how of ["inputNow", "input"]) {
  test(`rORBjT: a param wire's input applies after the instant that made it in the replay too (run.${how})`, () => {
    const g = wired({ demand: true });
    const run = createRun(g.composed, g.options);
    run.runUntil(0.011);
    if (how === "inputNow") run.inputNow(g.rebuild);
    else { run.input({ ...g.rebuild, T: 0.012 }); run.runUntil(0.012); }
    run.runUntil(0.0135);
    assertReplays(g, run, how, ["p", "c"]);
  });
}

/** A form's total and a clocked log of it: both start from `size` (4: their init throws; build-time `rows`). */
function form() {
  const F = tiny("form", { state: { n: "f64" }, inputs: false, ports: { out: {}, in: { e: { seam: "Event<{ n: f64 }>" } } } },
    { clock: () => ({ demand: true }), init: () => ({ n: 0 }), step: (s, c) => ({ n: s.n + c.inputs.e.length }), events: { in: { e: 8 } } });
  const T = tiny("trace", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { param: PARAM } },
    { clock: () => ({ tick: 1 / 10 }), init: (r) => { if (r.size === 4) throw new Error("4 rows do not start"); return { k: 0 }; }, step: (s) => ({ k: s.k + 1 }) });
  const program = ($) => T.grammar("trace").param("rows", { value: 4, min: 1, max: 9 }).size($.rows);
  const runtimes = [F.runtime, T.runtime];
  const composed0 = composedFrom(workbench("w").part(F.grammar("form")).part(program({ rows: 4 })).show("state"));
  const build = (_part, values) => runProgram(program, { values }).record;
  // the record `build` gives, which names the params its build read
  const composed = { ...composed0, parts: composed0.parts.map((p) => (p.name === "trace" ? { ...p, record: build("trace", { rows: 4 }) } : p)) };
  return { composed, options: { runtimes, build } };
}

test("an input that reaches a demand part only once the one before it has restarted a clocked part makes no instant", () => {
  const g = form();
  const run = createRun(g.composed, g.options);
  run.runUntil(0.05);
  // restarts `trace` on its 1/10 s clock, which has no instant at 1/20, so the record then reaches `form` beside it
  run.inputNow({ kind: "param", part: "trace", name: "rows", value: 3 });
  run.inputNow({ kind: "in", part: "form", name: "e", value: { n: 1 } });
  assert.deepEqual(run.hashes.map((h) => h.T), ["0"]);
  assertReplays(g, run, "restart", ["form", "trace"]);
});

test("a display run's step that moves to a stamp applies all of it, though its first input leaves a part waiting on a frame", () => {
  const M = tiny("mover", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: (r) => (r.size === 2 ? { frame: true } : { tick: 1 / 10 }), init: () => ({ k: 0 }), step: (s) => ({ k: s.k + 1 }) });
  const program = (size) => M.grammar("m").param("gain", { value: 1 }).size(size);
  const g = { composed: composedFrom(workbench("w").part(program(1)).show("state")), options: { runtimes: [M.runtime] } };
  const run = createRun(g.composed, { ...g.options, frames: "display" });
  run.step();
  run.input({ kind: "rebuild", part: "m", record: program(2).build(), T: 0.05 });
  run.input({ kind: "param", part: "m", name: "gain", value: 2, T: 0.05 });
  run.step();
  assert.deepEqual([run.seconds, run.params("m").gain], [0.05, 2]);
  assertReplays(g, run, "step", ["m"]);
});

// ---- fweVro: a question in a run made from a log, with a param wire's input held behind the instant that made it ----

const bore = (value) => ({ kind: "param", part: "vent", name: "bore", value });
const fromLog = () => {
  const g = greenhouse("tick");
  const options = { ...g.options, inputs: [{ kind: "param", T: 0, part: "vent", name: "level", value: 1, wire: "sensor.out.v" }] };
  return { g, run: createRun(g.composed, options) };
};

test("fweVro: before the first move of a run made from a log, run.refusal refuses a value that never builds", () => {
  const { run } = fromLog();
  assert.equal(run.refusal(bore(7))?.diagnostics[0].code, "N017");
  assert.deepEqual([run.hashes.length, run.log.inputs.length, run.params("vent").level], [0, 1, 0], "the question moved nothing");
  assert.throws(() => run.inputNow(bore(7)), /N017|never built/);
  assert.deepEqual([run.hashes.length, run.log.inputs.length], [0, 1], "the refused call changed nothing");
});

test("fweVro: what run.refusal takes there is what the run applies, judged under the held wire's value", () => {
  for (let value = 1; value <= 9; value++) {
    const { g, run } = fromLog();
    const said = run.refusal(bore(value));
    if (said) { assert.throws(() => run.inputNow(bore(value)), (x) => x.message === said.message); continue; }
    run.inputNow(bore(value));
    assert.deepEqual([run.params("vent").bore, run.state("vent").built], [value, value * 10], `bore ${value}`);
    assert.equal(replay(g.composed, g.options, JSON.parse(JSON.stringify(run.record()))).ok, true);
  }
});

test("fweVro: what the held instant's wires add applies after the edit, so the question is not judged under it", () => {
  // two wires from one reading; a hand-written log holds only `trim`'s input, so the instant at 0 adds `level`'s, which
  // applies after an edit made then
  const S = tiny("dial", { state: { n: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "n" } }, in: {} } },
    { clock: () => ({ tick: 1 / 10 }), init: () => ({ n: 0 }), step: () => ({ n: 1 }) });
  const V = tiny("valve", { state: { built: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { param: PARAM } },
    { clock: () => ({ tick: 1 / 10 }), init: (r) => ({ built: r.size ?? 0 }), step: (x) => x });
  const program = ($) => V.grammar("valve").param("level", { value: 0, min: 0, max: 9 }).param("trim", { value: 0, min: 0, max: 9 }).param("bore", { value: 1, min: 1, max: 9 }).size($.bore);
  const build = (_part, values) => {
    if ((values.bore + values.level) % 4 === 0) throw new Error(`bore ${values.bore} does not build at level ${values.level}`);
    return runProgram(program, { values }).record;
  };
  const runtimes = [S.runtime, V.runtime];
  const dial = S.grammar("dial"), valve = program({ level: 0, trim: 0, bore: 1 });
  const composed0 = composedFrom(workbench("w").part(dial).part(valve).wire(dial.out.v, valve.param.level).wire(dial.out.v, valve.param.trim).show("state"));
  const composed = { ...composed0, parts: composed0.parts.map((p) => (p.name === "valve" ? { ...p, record: build("valve", { level: 0, trim: 0, bore: 1 }) } : p)) };
  const inputs = [{ kind: "param", T: 0, part: "valve", name: "trim", value: 1, wire: "dial.out.v" }];
  for (let value = 1; value <= 9; value++) {
    const run = createRun(composed, { runtimes, build, inputs });
    const said = run.refusal({ kind: "param", part: "valve", name: "bore", value });
    // under level 0, which the edit applies under, only a multiple of 4 does not build
    assert.equal(said !== null, value % 4 === 0, `bore ${value}: ${said?.message}`);
    if (said) continue;
    run.inputNow({ kind: "param", part: "valve", name: "bore", value });
    assert.equal(run.params("valve").bore, value, `bore ${value}`);
  }
});

for (const moded of [false, true]) {
  for (const display of [false, true]) {
    test(`seeded walks of rebuilds that change clocks under ${moded ? "two param wires, one refused at times," : "a param wire"} replay after every call${display ? " (display frames)" : ""}`, () => {
      const total = { sameStamp: 0, demandOnly: 0, wired: 0, refused: 0 };
      for (let seed = 1; seed <= (moded ? 30 : 60); seed++) {
        const c = stampWalk(seed, 24, display, moded);
        for (const k of /** @type {const} */ (["sameStamp", "demandOnly", "wired", "refused"])) total[k] += c[k];
      }
      assert.ok(total.sameStamp > 100 && total.demandOnly > (moded ? 5 : 10) && total.wired > 100 && (!moded || total.refused > 10), JSON.stringify(total));
    });
  }
}
