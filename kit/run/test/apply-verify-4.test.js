// @ts-nocheck: the fixture Grammars are built at run time, so their builder chains are untyped.
// Probes from the fresh verification of cc416e0 (the third review's six fixes of the param apply path). The fixtures
// are neither a game nor a shader: a table whose row count is read at build time and a synth whose voice count is,
// as in apply-review-3.test.js. A skipped test is a red probe: a finding, its skip reason naming it.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, RunError, replay } from "../index.js";
import { run as runProgram, name, data } from "../../define/index.js";
import { compose } from "../../compose/index.js";
import { tiny } from "./helpers.js";

const PARAM = { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" };
const param = (part, n, value) => ({ kind: "param", part, name: n, value });
const isRefusal = (code) => (e) => e instanceof RunError && e.diagnostics.length === 1 && e.diagnostics[0].code === code;

/**
 * A producer `a` whose output steps through `seq` (one value per instant, then holds the last) wired to the table's
 * build-time param `rows` (3 builds; 13 builds and does not start; 7 does not build; 150 is over the declared max).
 * @param {number[]} seq @param {{ build?: boolean, tick?: number }} [o]
 */
function wiredSeq(seq, o = {}) {
  const P = tiny("lfo", { state: { n: "f64", k: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "n" } } } },
    { clock: () => ({ tick: o.tick ?? 1 / 4 }), init: () => ({ n: 3, k: 0 }), step: (s) => ({ n: seq[Math.min(s.k, seq.length - 1)], k: s.k + 1 }) });
  const T = tiny("table", { state: { rows: "f64", t: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { param: PARAM } },
    { clock: () => ({ tick: 1 / 4 }), init: (r) => { if (r.size === 13) throw new Error("13 rows do not start"); return { rows: r.size ?? -1, t: 0 }; }, step: (s) => ({ rows: s.rows, t: s.t + 1 }) });
  const sheet = ($) => T.grammar("sheet").param("rows", { value: 3, min: 1, max: 99 }).size($.rows);
  const a = P.grammar("a"), b = T.grammar("sheet").param("rows", { value: 3, min: 1, max: 99 }).size(3);
  const c = compose("w").part(a).part(b).wire(a.out.v, b.param.rows).build({ runtimes: [P.runtime, T.runtime] });
  const composed = { ...c, parts: c.parts.map((p) => (p.name === "sheet" ? { ...p, record: runProgram(sheet).record } : p)) };
  const build = (_p, values) => {
    if (values.rows === 7) throw new Error("7 rows do not build");
    return runProgram(sheet, { values }).record;
  };
  const options = { runtimes: [P.runtime, T.runtime], checkpointEvery: 0.25, ...(o.build === false ? {} : { build }) };
  return { composed, options };
}

const plain = (v) => JSON.parse(JSON.stringify(v));
const sig = (run) => JSON.stringify({ p: run.params("sheet"), s: run.state("sheet"), k: run.key("sheet"), d: run.diagnostics.map((d) => [d.code, d.T, d.param]), log: run.log.inputs, h: run.hashes });
/** Live, then the replay, a restart from the log, and a rewind and rerun; all four agree and none throws. */
function agree(composed, options, to, what) {
  const live = createRun(composed, options);
  live.runUntil(to);
  const want = sig(live);
  const r = replay(composed, options, plain(live.record()));
  assert.equal(r.ok, true, `${what}: replay ${JSON.stringify(r.diagnostics)}`);
  assert.equal(sig(r.run), want, `${what}: replay`);
  const again = createRun(composed, { ...options, inputs: plain(live.log.inputs) });
  again.runUntil(to);
  assert.equal(sig(again), want, `${what}: restart`);
  live.rewind(0);
  live.runUntil(to);
  assert.equal(sig(live), want, `${what}: rewind`);
  return live;
}

const SEQS = {
  "builds and starts, at 0 and later": { seq: [8, 9, 10], notes: [] },
  "builds and does not start, at 0": { seq: [13, 13, 13], notes: ["N017"] },
  "builds and does not start, later": { seq: [3, 8, 13, 13, 5], notes: ["N017"] },
  "does not build, at 0": { seq: [7, 7, 7], notes: ["N017"] },
  "does not build, later": { seq: [3, 6, 7, 7, 4], notes: ["N017"] },
  "does not fit the declaration, at 0": { seq: [150, 150], notes: ["N008"] },
  "does not fit the declaration, later": { seq: [3, 6, 150, 150, 2], notes: ["N008"] },
  "all four kinds in turn": { seq: [13, 7, 150, 8, 13, 7, 150, 5], notes: ["N017", "N017", "N008", "N017", "N017", "N008"] },
};
for (const [what, { seq, notes }] of Object.entries(SEQS)) {
  test(`verify4 1: a param wire into a build-time param, ${what}: live, replay, restart and rewind agree, and the notes are the ones expected`, () => {
    const { composed, options } = wiredSeq(seq);
    const live = agree(composed, options, 3, what);
    assert.deepEqual(live.diagnostics.map((d) => d.code), notes, what);
    // $ and the state agree on the rows at every stage: never a value under a build made without it
    assert.equal(live.params("sheet").rows, live.state("sheet").rows, "the value in $ is the one the part was built with");
  });
}

test("verify4 1: a wire's input a live run would have refused, hand-inserted into a log, is judged where it applies and not built unjudged", () => {
  const { composed, options } = wiredSeq([3, 3]);
  const wire = "a.out.v";
  // a misfit (150) is refused at createRun with its code, as a host's input is: the fit is judged as it is logged
  assert.throws(() => createRun(composed, { ...options, inputs: [{ kind: "param", part: "sheet", name: "rows", value: 150, T: "0", wire }] }), isRefusal("N008"));
  // one that does not build or start is logged and noted where it applies, and never reaches $
  for (const [value, code] of [[7, "N017"], [13, "N017"]]) {
    for (const T of ["0", "1/4"]) {
      let run, threw = null;
      try { run = createRun(composed, { ...options, inputs: [{ kind: "param", part: "sheet", name: "rows", value, T, wire }] }); run.runUntil(1); } catch (e) { threw = e; }
      assert.equal(threw, null, `value ${value} at ${T}: ${threw?.message}`);
      assert.equal(run.params("sheet").rows, run.state("sheet").rows, `value ${value} at ${T}: $ is the build's`);
      assert.equal(run.params("sheet").rows, 3, `value ${value} at ${T}: not applied`);
      assert.deepEqual(run.diagnostics.map((d) => d.code), [code], `value ${value} at ${T}`);
    }
  }
});

test("verify4 2: the same wire in a run given no build: one N010 per value, the run goes on, replay equal, and a host's own input is refused to its caller", () => {
  const { composed, options } = wiredSeq([8, 8, 9, 9, 8, 8], { build: false });
  const live = createRun(composed, options);
  live.runUntil(2);
  assert.deepEqual(live.diagnostics.map((d) => [d.code, d.T]), [["N010", "0"], ["N010", "1/2"], ["N010", "1"]], "8, then 9, then 8 again: once per run of one value");
  assert.deepEqual(live.log.inputs, []);
  assert.equal(live.state("sheet").t, 9);
  const r = replay(composed, options, plain(live.record()));
  assert.equal(r.ok, true);
  assert.deepEqual(r.run.diagnostics, live.diagnostics);
  assert.throws(() => live.inputNow(param("sheet", "rows", 8)), isRefusal("N010"));
  assert.throws(() => live.input({ ...param("sheet", "rows", 8), T: 3 }), isRefusal("N010"));
  assert.equal(live.refusal(param("sheet", "rows", 8))?.diagnostics[0].code, "N010");
  live.rewind(0.3);
  live.runUntil(2);
  assert.deepEqual(live.diagnostics.map((d) => d.code), ["N010", "N010", "N010"], "a rewind and rerun repeats nothing");
  // createRun with the host's input in the log is refused there
  assert.throws(() => createRun(composed, { ...options, inputs: [{ ...param("sheet", "rows", 8), T: 0 }] }), isRefusal("N010"));
});

// ---- 3: run.refusal against the truth ----

/** A table whose init draws and fails on a draw under 1/2 for 6 rows, whose step draws, beside a synth whose init draws too. */
function drawing() {
  const T = tiny("table", { state: { rows: "f64", x: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { param: PARAM } },
    { clock: () => ({ tick: 1 / 4 }), init: (r, ctx) => { const x = ctx.rng(); if (r.size === 6 && x < 0.5) throw new Error("the sample is empty"); return { rows: r.size ?? -1, x }; }, step: (s, ctx) => ({ rows: s.rows, x: ctx.rng() }) });
  const S = tiny("synth", { state: { voices: "f64", x: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { param: PARAM } },
    { clock: () => ({ tick: 1 / 3 }), init: (r, ctx) => { const x = ctx.rng(); if (r.size === 4 && x > 0.5) throw new Error("the voices clash"); return { voices: r.size ?? -1, x }; }, step: (s) => ({ voices: s.voices, x: s.x }) });
  const sheet = ($) => T.grammar("sheet").param("rows", { value: 3, min: 1, max: 99 }).size($.rows);
  const pad = ($) => S.grammar("pad").param("voices", { value: 2, min: 1, max: 16 }).size($.voices);
  const c = compose("desk").part(T.grammar("sheet").param("rows", { value: 3, min: 1, max: 99 }).size(3)).part(S.grammar("pad").param("voices", { value: 2, min: 1, max: 16 }).size(2)).build({ runtimes: [T.runtime, S.runtime] });
  const composed = { ...c, parts: [{ ...c.parts[0], record: runProgram(sheet).record }, { ...c.parts[1], record: runProgram(pad).record }] };
  const build = (part, values) => runProgram(part === "pad" ? pad : sheet, { values }).record;
  return { composed, options: { runtimes: [T.runtime, S.runtime], checkpointEvery: 0.25, build } };
}
const code = (f) => { try { f(); return null; } catch (e) { if (!(e instanceof RunError)) throw e; return e.diagnostics[0].code; } };

test("verify4 3: run.refusal agrees with run.inputNow on a run restarted from the same log and stood at the same T, at many instants, for parts that draw in init and in step", () => {
  const { composed, options } = drawing();
  const live = createRun(composed, options);
  const asks = [param("sheet", "rows", 6), param("sheet", "rows", 5), param("pad", "voices", 4), param("pad", "voices", 5), param("sheet", "rows", 13)];
  let n = 0, refused = 0;
  const disagreements = [];
  for (let k = 0; k < 60; k++) {
    // asked twice (a kept answer), and at an in-between time too
    const t = k % 3 === 1 ? 0.125 * k + 0.05 : 0.125 * k;
    live.runUntil(t);
    for (const e of asks) for (const again of [0, 1]) {
      const asked = live.refusal(e)?.diagnostics[0].code ?? null;
      const fresh = createRun(composed, { ...options, inputs: plain(live.log.inputs) });
      fresh.runUntil(t);
      const now = code(() => fresh.inputNow(e));
      n++; refused += asked ? 1 : 0;
      if (asked !== now) disagreements.push({ t, e: `${e.part}.${e.name}=${e.value}`, asked, now, again });
    }
  }
  assert.ok(refused > 20 && refused < n - 20, `the probe saw both answers: ${refused} of ${n}`);
  assert.deepEqual(disagreements.slice(0, 3), []);
});

// The case the fix covers by trace. Part `a`'s edge cell -> px exists once its size is 4 or more, and so does part
// `b`'s; the glue ties the two (a.cell -> b.cell, a.px -> b.px), so once both have edges they must be the same size
// (S253). a at 6 rows starts alone; with b rebuilt to 5 it does not (a failed re-plan fails the rebuild). b's
// rebuild is logged before the question, stamped ahead of it, and applied between two questions with nothing logged.
function tied() {
  const mk = (n) => tiny(n, {
    state: { n: "f64" }, inputs: false,
    frames: { cell: { dims: 2, note: "cells" }, px: { dims: 2, note: "pixels" } },
    edges: (r) => (r.size >= 4 ? [{ from: "cell", to: "px", scale: r.size, offset: 0 }] : []),
    ports: { out: {}, in: {} }, slots: { param: PARAM },
  }, { clock: () => ({ tick: 1 / 4 }), init: () => ({ n: 0 }), step: (s) => ({ n: s.n + 1 }) });
  const A = mk("ea"), B = mk("eb");
  const a = A.grammar("a").param("size", { value: 2, min: 1, max: 99 }).size(2), b = B.grammar("b").size(2);
  const composed = compose("tied").part(a).part(b).frame(a.frame.cell, b.frame.cell, { scale: 1 }).frame(a.frame.px, b.frame.px, { scale: 1 }).build({ runtimes: [A.runtime, B.runtime] });
  const progA = ($) => A.grammar("a").param("size", { value: 2, min: 1, max: 99 }).size($.size);
  const withA = { ...composed, parts: composed.parts.map((p) => (p.name === "a" ? { ...p, record: runProgram(progA).record } : p)) };
  const build = (_p, values) => runProgram(progA, { values }).record;
  return { composed: withA, options: { runtimes: [A.runtime, B.runtime], checkpointEvery: 0.25, build }, bSize: (n) => B.grammar("b").size(n).build() };
}

test("verify4 3: a rebuild of another part, logged ahead and applied between two questions, changes whether this part's record starts: the second question says so", () => {
  const { composed, options, bSize } = tied();
  const live = createRun(composed, options);
  live.runUntil(0.1);
  const ask = param("a", "size", 6);
  // the fixture is a fixture: alone, a at 6 starts, and with b at 5 it does not
  assert.equal(code(() => createRun(composed, options).inputNow(ask)), null);
  const probe = createRun(composed, { ...options, inputs: [{ kind: "rebuild", part: "b", record: bSize(5), T: 0.05 }] });
  probe.runUntil(0.1);
  assert.equal(probe.builds[0].ok, true, "b alone rebuilds");
  assert.equal(code(() => probe.inputNow(ask)), "N017", "a at 6 with b at 5 does not start");
  live.input({ kind: "rebuild", part: "b", record: bSize(5), T: 0.3 });
  const before = live.refusal(ask);
  assert.equal(before, null, "b's rebuild waits ahead of a's stamp: a at 6 starts as of now");
  live.runUntil(0.5);
  assert.equal(live.builds[0].ok, true);
  const after = live.refusal(ask)?.diagnostics[0].code ?? null;
  assert.equal(after, "N017", "b is rebuilt now: the question follows the run");
  assert.equal(code(() => live.inputNow(ask)), "N017", "and so does the call");
});

// ---- 4: over-blocking ----

test("verify4 4: after a refused edit, the next legitimate edit of the same param, of another param, and of another part applies with no note; a rewind and rerun keep that", () => {
  for (const send of ["inputNow", "input"]) {
    const { composed, options } = drawing();
    const live = createRun(composed, options);
    live.runUntil(0.5);
    const T = (t) => (send === "input" ? { T: t } : {});
    const mk = (e, t) => ({ ...e, ...T(t) });
    // several refusals of each kind, none leaving a trace
    for (const [v, c] of [[150, "N008"], [13.5, null], [0, "N008"]]) if (c) assert.equal(code(() => live[send](mk(param("sheet", "rows", v), 0.6))), c);
    assert.equal(live.diagnostics.length, 0);
    live[send](mk(param("sheet", "rows", 4), 0.6));
    live[send](mk(param("pad", "voices", 3), 0.7));
    live[send](mk(param("sheet", "rows", 8), 0.8));
    live.runUntil(2);
    assert.deepEqual(live.diagnostics, [], send);
    assert.deepEqual([live.params("sheet").rows, live.state("sheet").rows, live.params("pad").voices, live.state("pad").voices], [8, 8, 3, 3], send);
    assert.deepEqual(live.builds.map((b) => b.ok), [true, true, true]);
    if (send === "input") {
      live.rewind(0.9);
      live.runUntil(2);
      assert.deepEqual([live.diagnostics.length, live.params("sheet").rows, live.params("pad").voices], [0, 8, 3], `${send}: rewound`);
    }
  }
});

test("verify4 4: refusals of a value that builds and does not start, then edits of the same param at one stamp with another input of the part waiting: no note, the last value in force", () => {
  const { composed, options } = desk6();
  const live = createRun(composed, options);
  live.runUntil(0.3);
  assert.equal(code(() => live.inputNow(param("sheet", "rows", 150))), "N008");
  assert.equal(code(() => live.input({ ...param("sheet", "rows", 6), T: 0.4 })), null);
  live.input({ ...param("sheet", "gain", 2), T: 0.4 });
  live.input({ ...param("sheet", "rows", 9), T: 0.4 });
  live.runUntil(1);
  assert.deepEqual([live.diagnostics, live.params("sheet"), live.state("sheet").rows], [[], { rows: 9, gain: 2 }, 9]);
});

// ---- 6: records that cannot be keyed ----

const CYCLE = (r) => { const x = { ...r }; x.self = x; return x; };
const BIG = (r) => ({ ...r, size: 10n });
for (const [what, odd] of [["a cycle", CYCLE], ["a bigint", BIG]]) {
  test(`verify4 6: a host build's record that is ${what}: a param edit is refused N017 asked, sent and logged; behind a waiting input it is noted; a rebuild input fails; nothing throws`, () => {
    const base = desk6();
    const build = (part, values) => (values.rows === 6 ? odd(base.options.build(part, values)) : base.options.build(part, values));
    const options = { ...base.options, build };
    const live = createRun(base.composed, options);
    live.runUntil(0.5);
    assert.equal(live.refusal(param("sheet", "rows", 6))?.diagnostics[0].code, "N017");
    assert.equal(code(() => live.inputNow(param("sheet", "rows", 6))), "N017");
    assert.equal(code(() => live.input({ ...param("sheet", "rows", 6), T: 0.7 })), "N017");
    assert.deepEqual([live.log.inputs, live.diagnostics], [[], []]);
    live.input({ ...param("sheet", "gain", 2), T: 0.6 });
    live.input({ ...param("sheet", "rows", 6), T: 0.7 });
    live.runUntil(1);
    assert.deepEqual(live.diagnostics.map((d) => [d.code, d.param]), [["N017", "rows"]]);
    assert.deepEqual(live.params("sheet"), { rows: 3, gain: 2 });
    const r = replay(base.composed, options, plain(live.record()));
    assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
    assert.deepEqual(r.run.diagnostics, live.diagnostics);
    live.input({ kind: "rebuild", part: "sheet", record: odd(base.composed.parts[0].record), T: 1.1 });
    live.runUntil(2);
    assert.equal(live.builds.at(-1).ok, false);
  });

  test(`verify4 6: ${what} as a waiting rebuild's record, in a run with no clocked part running (the scheduler's reachesDemand keys it): runUntil does not throw`, () => {
    // the part is stopped (its init throws), so no clocked part runs and reachesDemand keys the waiting rebuild's record
    const { composed, options } = desk6({ demand: true, stopped: true });
    const live = createRun(composed, options);
    live.runUntil(0);
    assert.equal(live.snapshot("sheet").state, null);
    // the same-key and the unkeyable cases of a demand run: a rebuild of a demand part is looked at by reachesDemand
    let threw = null;
    try {
      live.input({ kind: "rebuild", part: "sheet", record: odd(composed.parts[0].record), T: 0.5 });
      live.runUntil(1);
    } catch (e) { threw = e; }
    assert.equal(threw, null, `${threw?.constructor?.name}: ${threw?.message}`);
  });
}

/** The table of `desk()` with one part and, with `demand`, on a demand clock; with `stopped`, one whose init throws at the start. @param {{ demand?: boolean, stopped?: boolean }} [o] */
function desk6(o = {}) {
  const clock = () => (o.demand ? { demand: true } : { tick: 1 / 4 });
  const T = tiny("table", { state: { rows: "f64", t: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { param: PARAM } },
    { clock, init: (r) => { if (o.stopped && r.size === 3) throw new Error("3 rows do not start"); return { rows: r.size ?? -1, t: 0 }; }, step: (s, ctx) => ({ rows: s.rows, t: s.t + ctx.params.gain }) });
  const sheet = ($) => T.grammar("sheet").param("rows", { value: 3, min: 1, max: 99 }).param("gain", { value: 1, min: 0, max: 4 }).size($.rows);
  const c = compose("desk").part(T.grammar("sheet").param("rows", { value: 3, min: 1, max: 99 }).param("gain", { value: 1, min: 0, max: 4 }).size(3)).build({ runtimes: [T.runtime] });
  const composed = { ...c, parts: [{ ...c.parts[0], record: runProgram(sheet).record }] };
  return { composed, options: { runtimes: [T.runtime], checkpointEvery: 0.25, build: (_p, values) => runProgram(sheet, { values }).record } };
}
