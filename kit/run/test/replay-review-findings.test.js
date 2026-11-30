// @ts-nocheck: the fixture Grammars are built at run time, so their builder chains are untyped.
// Two ways a replay of run.record() differs from the live run, both older than 43852ae and not yet fixed (review
// rev-replay, 2026-11-30). Serves an irrigation controller whose sensor sets a valve's size and flow, and a display
// that changes a gauge from frame-driven to ticking, beside the founding examples.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, replay } from "../index.js";
import { workbench } from "../../workbench/index.js";
import { name, data, run as runProgram } from "../../define/index.js";
import { tiny, composedFrom } from "./helpers.js";

const PARAM = { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" };
const replayOf = (g, run) => replay(g.composed, g.options, JSON.parse(JSON.stringify(run.record())));

// In the live run `waits` (param-wires.js) holds only the wires before the one being fed, so `bore` is built under the
// old `level`, refused and never logged. A replay's feed finds the later wire's `level` in the log, takes `bore` as
// waiting behind it, builds nothing, logs it and applies it under the new level.
test("a param wire's refused value stays refused in a replay when a later wire sets another param of the part", () => {
  const S = tiny("probe", { state: { n: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "n" } }, in: {} } },
    { clock: () => ({ tick: 1 / 10 }), init: () => ({ n: 0 }), step: () => ({ n: 1 }) });
  const V = tiny("valve", { state: { built: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { param: PARAM } },
    { clock: () => ({ tick: 1 / 10 }), init: (r) => ({ built: r.size ?? 0 }), step: (x) => x });
  const program = ($) => V.grammar("valve").param("bore", { value: 2, min: 0, max: 9 }).param("level", { value: 0, min: 0, max: 9 }).size($.bore);
  const build = (_part, values) => {
    if (values.bore === 1 && values.level === 0) throw new Error("bore 1 does not build at level 0");
    return runProgram(program, { values }).record;
  };
  const runtimes = [S.runtime, V.runtime];
  const probe = S.grammar("probe"), valve = program({ bore: 2, level: 0 });
  const composed0 = composedFrom(workbench("w").part(probe).part(valve).wire(probe.out.v, valve.param.bore).wire(probe.out.v, valve.param.level).show("state"));
  const composed = { ...composed0, parts: composed0.parts.map((p) => (p.name === "valve" ? { ...p, record: build("valve", { bore: 2, level: 0 }) } : p)) };
  const g = { composed, options: { runtimes, build } };
  const run = createRun(g.composed, g.options);
  run.runUntil(0);
  const view = (x) => ({ params: x.params("valve"), state: x.state("valve"), key: x.key("valve"), hashes: x.hashes, builds: x.builds, diagnostics: x.diagnostics, log: x.log.inputs });
  const live = structuredClone(view(run));
  assert.deepEqual(live.log.map((e) => e.name), ["level"], "the refused bore is not logged");
  assert.deepEqual(live.diagnostics.map((d) => d.code), ["N017"]);
  const r = replayOf(g, run);
  assert.deepEqual(view(r.run), live, "a replay");
  const restarted = createRun(g.composed, { ...g.options, inputs: JSON.parse(JSON.stringify(run.log.inputs)) });
  restarted.runUntil(0);
  assert.deepEqual(view(restarted), live, "a restart from the log");
  run.rewind(0);
  assert.deepEqual(view(run), live, "a rewind to the run's T");
  run.runUntil(0.25);
  assert.equal(replayOf(g, run).ok, true);
});

// run.input takes a frame stamped at run.T after an input was applied there with no instant. The replay holds the
// frame from the start, so it runs an instant at that stamp that the live run did not. The driver and runUntil log
// frames after run.T only.
test("a frame logged by hand at the stamp of an input already applied replays as it ran", { skip: "2dmv0F" }, () => {
  const G = tiny("gauge", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: (r) => (r.size === 2 ? { tick: 1 / 10 } : { frame: true }), init: () => ({ k: 0 }), step: (s) => ({ k: s.k + 1 }) });
  const runtimes = [G.runtime];
  const g = { composed: composedFrom(workbench("w").part(G.grammar("g").size(1)).show("state")), options: { runtimes } };
  const run = createRun(g.composed, { ...g.options, frames: "display" });
  run.step();
  run.inputNow({ kind: "rebuild", part: "g", record: G.grammar("g").size(2).build() });
  try { run.input({ kind: "frame", T: run.T }); } catch { /* refusing it is a fix too */ }
  const r = replayOf(g, run);
  assert.equal(r.ok, true, r.diagnostics[0]?.message);
});
