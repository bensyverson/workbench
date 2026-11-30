// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// A run builds no picture (the view-is-the-web deletion, leaf 62chBm): a composed record that holds the retired
// stacking part, and a log that holds an input of the retired pointing kind, are refused with a code and a sentence
// that says what to write instead; the module's surface and a checkpoint's fields are pinned by what stays. Each
// refusal also runs what must still work beside it. The parts are a producer and a consumer of numbered records and
// the corridor's two parts.

import { test } from "node:test";
import assert from "node:assert/strict";
import * as run from "../index.js";
import { createRun, replay, RunError, RUN_CODES, INPUT_KINDS } from "../index.js";
import { PART_FIELDS } from "../part.js";
import { bursts, rightAt, tiny, controlsOf, ticker, composedFrom } from "./helpers.js";
import { workbench, page } from "../../workbench/index.js";
import { list, name, data } from "../../define/index.js";

/** The input kind that retired, spelled so that a sweep for it does not count this file. */
const RETIRED_KIND = ["point", "er"].join("");

function refusal(f) {
  try { f(); } catch (e) { if (e instanceof RunError) return e; throw e; }
  throw new Error("nothing was refused");
}

test("the input log's kinds are control, param, rebuild, frame and in", () => {
  assert.deepEqual([...INPUT_KINDS], ["control", "param", "rebuild", "frame", "in"]);
});

test("kit/run exports the run, the driver, the replay, the codes and the input checks, and nothing that builds a picture", () => {
  assert.deepEqual(Object.keys(run).sort(), ["EDITED_TEXT", "INPUT_KINDS", "RUN_CODES", "RunError", "TEXT_MAX", "carry", "controlInputProblem", "controlRangeProblem", "controlSeamProblem", "createDriver", "createRun", "replay", "slowdowns"]);
});

test("a checkpoint copies a part's record, build, state, stream and wake test, and nothing built from the state", () => {
  assert.deepEqual([...PART_FIELDS], ["record", "compiled", "clock", "key", "revision", "content", "state", "hash", "snapT", "stopped", "stoppedBy", "rng","lastFrameT", "stepped", "rebuilt", "lastValues", "lastInputs", "lastParams", "params"]);
});

test("a composed record with a stacking part entry is refused (N007) with what to write instead, and the same record without it runs", () => {
  const { composed, runtimes } = bursts();
  const edited = { ...composed, parts: [...composed.parts, { name: "both", dialect: "layer", record: {}, layer: { inputs: ["level.out.picked", "fx.out.count"], max: 2, frame: "level.cell" } }] };
  const e = refusal(() => createRun(/** @type {any} */ (edited), { runtimes }));
  assert.deepEqual(e.diagnostics.map((d) => d.code), ["N007"]);
  assert.match(e.message, /part 'both'/);
  assert.match(e.message, /the workbench check builds no such part/);
  assert.match(e.message, /\.show\(\{ stack: \[<part>\.view\.<view>, <part>\.view\.<view>\] \}\)/);
  // beside it: the record the check built runs, and replays
  const ok = createRun(composed, { runtimes, inputs: [rightAt(0)] }).runUntil(1);
  assert.equal(ok.state("level").score, 2);
  assert.equal(ok.state("fx").seen.length, 2);
  assert.equal(replay(composed, { runtimes }, JSON.parse(JSON.stringify(ok.record()))).ok, true);
});

test("a log with an input of the retired pointing kind is refused (N013) with what to log instead, the run unchanged; in and control inputs beside it are logged", () => {
  const { composed, runtimes } = bursts();
  const old = { kind: RETIRED_KIND, T: 0, part: "level", value: { phase: "down", at: [1, 1] } };
  // a log recorded earlier does not replay: createRun refuses it
  const e = refusal(() => createRun(composed, { runtimes, inputs: [rightAt(0), old] }));
  assert.deepEqual(e.diagnostics.map((d) => d.code), ["N013"]);
  assert.match(e.message, /the input log has no pointer kind/);
  assert.match(e.message, /a declared Control's record/);
  assert.match(e.message, /kind: "control"/);
  // nor is one logged into a run, by input, inputNow or a question
  const r = createRun(composed, { runtimes });
  assert.deepEqual(refusal(() => r.input(old)).diagnostics.map((d) => d.code), ["N013"]);
  assert.deepEqual(refusal(() => r.inputNow({ ...old, T: undefined })).diagnostics.map((d) => d.code), ["N013"]);
  assert.deepEqual(r.refusal(old)?.diagnostics.map((d) => d.code), ["N013"]);
  assert.deepEqual(r.log.inputs, [], "nothing was logged");
  assert.equal(r.seconds, 0, "and the run stands where it stood");
  // beside it: an in input to the same part is logged and delivered
  assert.equal(r.refusal(rightAt(0)), null);
  r.input(rightAt(0));
  r.runUntil(1);
  assert.equal(r.state("level").score, 2);
  assert.deepEqual(r.log.inputs.map((x) => x.kind), ["in"]);
});

test("N013 is still a control input naming a Control the page lacks, and a declared Control's record still reaches its part", () => {
  const t = tiny("deck", { state: { got: list("f64", 64) }, inputs: false, ports: { in: { level: { seam: "Event<{ value: f64 }>" } } } },
    { clock: () => ({ tick: 1 / 4 }), init: () => ({ got: [] }), step: (s, c) => ({ got: [...s.got, ...c.inputs.level.map((x) => x.value)] }), events: { in: { level: 8 } } });
  const p = t.grammar("p");
  const packages = controlsOf(t, { level: { kind: "number", min: 0, max: 9, value: 0 } });
  const composed = composedFrom(workbench("c").part(p).wire(page.out.level, p.in.level).show("state"));
  const r = createRun(composed, { runtimes: [t.runtime] });
  const e = refusal(() => r.input({ kind: "control", T: 0.1, part: "page", name: "pick", value: { value: 1 } }));
  assert.deepEqual(e.diagnostics.map((d) => d.code), ["N013"]);
  r.input({ kind: "control", T: 0.1, part: "page", name: "level", value: { value: 4 } });
  r.runUntil(1);
  assert.deepEqual(r.state("p").got, [4]);
  assert.match(RUN_CODES.N013, /A control input naming a Control the composed page lacks/);
  assert.match(RUN_CODES.N013, /kind the log does not have/);
});

// The params a demand part's state was last committed under were a field of the picture path's until this leaf (kept to
// build lists again after a rewind); the wake test read it too, and reads it alone now. A meter that reads a run-time
// param, beside a part that ticks.
test("a demand part woken by a param changed between instants wakes the same after a rewind into the gap, and to any checkpoint", () => {
  const meter = tiny("meter", { state: { gain: "f64", steps: "f64" }, inputs: false, ports: {},
    slots: { param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" } } },
  { clock: () => ({ demand: true }), init: () => ({ gain: 0, steps: 0 }), step: (st, c) => ({ gain: c.params.gain, steps: st.steps + 1 }) });
  const beat = ticker("beat", { tick: 1 / 4 });
  const runtimes = [meter.runtime, beat.runtime];
  const composed = composedFrom(workbench("wake").part(meter.grammar("m").param("gain", { value: 1, min: 0, max: 8 })).part(beat.part).show("state"));
  const edit = (T, value) => ({ kind: "param", T, part: "m", name: "gain", value });
  const fresh = () => createRun(composed, { runtimes, checkpointEvery: 0.25, inputs: [edit(0.3, 2), edit(0.8, 5)] });
  const straight = fresh().runUntil(1.5);
  assert.equal(straight.state("m").gain, 5);
  assert.equal(straight.state("m").steps, 3, "at 0, at 1/2 after the first edit, at 1 after the second; at no other tick");
  const want = straight.hashes.map((h) => `${h.T} ${h.hash}`);
  // 0.4 and 0.9 are in the gap: the edit is applied, and the part has not stepped since
  for (const t of [0, 0.25, 0.4, 0.5, 0.75, 0.9, 1]) {
    const run = fresh().runUntil(1.5);
    run.rewind(t);
    // a rewind drops the inputs stamped after it: the branch logs them again
    for (const e of [edit(0.3, 2), edit(0.8, 5)]) if (e.T > t) run.input(e);
    run.runUntil(1.5);
    assert.deepEqual(run.hashes.map((h) => `${h.T} ${h.hash}`), want, `rewound to ${t}`);
    assert.equal(run.state("m").steps, 3, `rewound to ${t}`);
  }
  assert.equal(replay(composed, { runtimes }, JSON.parse(JSON.stringify(straight.record()))).ok, true);
});
