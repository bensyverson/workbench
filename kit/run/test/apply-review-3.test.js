// @ts-nocheck: the fixture Grammars are built at run time, so their builder chains are untyped.
// Probes from the independent review of a08c57c (a build-time param edit is a trial and then a commit, so its value is
// in `$` only with the build made for it; a failed one is noted N017), with 55dc6b8 and bef68aa. Each test is a
// finding's reproduction or a check that held; a skipped one is a finding filed and not fixed, and its skip reason
// names it. The fixtures are neither a game nor a shader: a table whose row count is read at build time, and a synth
// whose voice count is.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, RunError, replay } from "../index.js";
import { run as runProgram, name, data } from "../../define/index.js";
import { compose } from "../../compose/index.js";
import { tiny } from "./helpers.js";

const PARAM = { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" };
const isRefusal = (code) => (e) => e instanceof RunError && e.diagnostics.length === 1 && e.diagnostics[0].code === code;
const param = (part, n, value) => ({ kind: "param", part, name: n, value });

/**
 * A table `sheet` (its row count `rows` is read at build time: the record's size; `gain` at run time) beside a synth
 * `pad` (its voice count `voices` is read at build time). A table of 13 rows builds and does not start (its init
 * throws); 7 rows do not build; 5 rows build only at gain 2. Each init draws from the part's stream.
 * @param {{ clock?: any, init?: Function, build?: Function }} [o]
 */
function desk(o = {}) {
  const T = tiny("table", { state: { rows: "f64", first: "f64", t: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { param: PARAM } }, {
    clock: () => o.clock ?? { tick: 1 / 4 },
    init: o.init ?? ((r, ctx) => { if (r.size === 13) throw new Error("13 rows do not start"); return { rows: r.size ?? -1, first: ctx.rng(), t: 0 }; }),
    step: (s, ctx) => ({ rows: s.rows, first: s.first + ctx.rng() * 0, t: s.t + ctx.params.gain }),
  });
  const S = tiny("synth", { state: { voices: "f64", t: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { param: PARAM } }, {
    clock: () => o.clock ?? { tick: 1 / 4 },
    init: (r) => { if (r.size === 11) throw new Error("11 voices do not start"); return { voices: r.size ?? -1, t: 0 }; },
    step: (s) => ({ voices: s.voices, t: s.t + 1 }),
  });
  const sheet = ($) => T.grammar("sheet").param("rows", { value: 3, min: 1, max: 99 }).param("gain", { value: 1, min: 0, max: 4 }).size($.rows);
  const pad = ($) => S.grammar("pad").param("voices", { value: 2, min: 1, max: 16 }).size($.voices);
  const c = compose("desk").part(T.grammar("sheet").param("gain", { value: 1, min: 0, max: 4 }).size(3)).part(S.grammar("pad").size(2)).build({ runtimes: [T.runtime, S.runtime] });
  const composed = { ...c, parts: [{ ...c.parts[0], record: runProgram(sheet).record }, { ...c.parts[1], record: runProgram(pad).record }] };
  const calls = [];
  const build = o.build ?? ((part, values) => {
    calls.push({ part, ...values });
    if (part === "pad") return runProgram(pad, { values }).record;
    if (values.rows === 7) throw new Error("7 rows do not build");
    if (values.rows === 5 && values.gain !== 2) throw new Error("5 rows build only at gain 2");
    return runProgram(sheet, { values }).record;
  });
  return { composed, options: { runtimes: [T.runtime, S.runtime], checkpointEvery: 0.25, build }, calls, sheet, pad };
}

/** Everything of a run a refused or failed edit must leave alone. */
const whole = (run) => JSON.stringify({ record: run.record(), sheet: [run.params("sheet"), run.state("sheet"), run.key("sheet")], pad: [run.params("pad"), run.state("pad"), run.key("pad")], revision: run.revision, diagnostics: run.diagnostics, next: run.nextInstant() });
/** A replay and a restart from the log, held to the live run: hashes, build events, notes, params and log. */
function sameAgain(composed, options, live, to) {
  const r = replay(composed, options, JSON.parse(JSON.stringify(live.record())));
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
  assert.deepEqual(r.run.diagnostics, live.diagnostics, "the replay's notes");
  assert.deepEqual(r.run.log, live.log, "the replay's log");
  for (const p of ["sheet", "pad"]) assert.deepEqual([r.run.params(p), r.run.state(p)], [live.params(p), live.state(p)], `the replay's ${p}`);
  const again = createRun(composed, { ...options, inputs: JSON.parse(JSON.stringify(live.log.inputs)) });
  again.runUntil(to);
  assert.deepEqual(again.hashes, live.hashes, "the restart's hashes");
  assert.deepEqual(again.diagnostics, live.diagnostics, "the restart's notes");
}

test("review 3-1 (held): a preset's several values put in force at once all apply, run time and build time, on two parts, with no note, and replay", () => {
  for (const send of ["inputNow", "input"]) {
    const { composed, options } = desk();
    const live = createRun(composed, options);
    live.runUntil(0.5);
    const T = send === "input" ? { T: 0.6 } : {};
    for (const e of [param("sheet", "gain", 2), param("sheet", "rows", 5), param("pad", "voices", 8), param("sheet", "rows", 9), param("sheet", "gain", 3)]) live[send]({ ...e, ...T });
    live.runUntil(1);
    assert.deepEqual(live.diagnostics, [], send);
    assert.deepEqual([live.params("sheet"), live.state("sheet").rows, live.params("pad"), live.state("pad").voices], [{ rows: 9, gain: 3 }, 9, { voices: 8 }, 8], send);
    assert.equal(live.builds.every((b) => b.ok), true);
    sameAgain(composed, options, live, 1);
  }
});

test("review 3-2 (held): two edits of one build-time param at one stamp, the second failing to start: the first's value and build stand, one N017, and replay, restart and rewind agree", () => {
  const { composed, options } = desk();
  const live = createRun(composed, options);
  live.runUntil(0.5);
  live.input({ ...param("sheet", "rows", 4), T: 0.7 });
  live.input({ ...param("sheet", "rows", 13), T: 0.7 });
  live.input({ ...param("sheet", "rows", 7), T: 0.7 });
  live.input({ ...param("pad", "voices", 11), T: 0.7 });
  live.runUntil(1);
  assert.deepEqual([live.params("sheet"), live.state("sheet").rows], [{ rows: 4, gain: 1 }, 4], "the value in $ is the build's");
  assert.deepEqual([live.params("pad"), live.state("pad").voices], [{ voices: 2 }, 2]);
  assert.deepEqual(live.diagnostics.map((d) => [d.code, d.part, d.param, d.T]), [["N017", "sheet", "rows", "7/10"], ["N017", "sheet", "rows", "7/10"], ["N017", "pad", "voices", "7/10"]]);
  const was = JSON.stringify([live.hashes, live.diagnostics, live.builds, live.params("sheet"), live.state("sheet")]);
  for (const t of [0.72, 0.8]) {
    live.rewind(t);
    assert.deepEqual(live.params("sheet"), { rows: 4, gain: 1 }, `rewound to ${t}`);
    live.runUntil(1);
    assert.equal(JSON.stringify([live.hashes, live.diagnostics, live.builds, live.params("sheet"), live.state("sheet")]), was, `rewound to ${t}`);
  }
  sameAgain(composed, options, live, 1);
});

test("review 3-3 (held): a trial made when an edit is logged ahead is the build the commit puts in force, or is made again: behind a rebuild that fails, one that keeps the key, another part's edit, and an instant", () => {
  const cases = {
    "a failed rebuild of the part, logged later and stamped before": (live, c) => { const r = structuredClone(c.parts[0].record); r.size = 13; live.input({ kind: "rebuild", part: "sheet", record: r, T: 0.6 }); },
    "a rebuild of the part that keeps its key": (live, c) => { const r = structuredClone(c.parts[0].record); r.params.gain.value = 3; live.input({ kind: "rebuild", part: "sheet", record: r, T: 0.6 }); },
    "another part's build-time edit": (live) => { live.input({ ...param("pad", "voices", 5), T: 0.6 }); },
    "a run-time edit of the part": (live) => { live.input({ ...param("sheet", "gain", 2), T: 0.6 }); },
    "nothing": () => {},
  };
  for (const [what, between] of Object.entries(cases)) {
    const { composed, options } = desk();
    const live = createRun(composed, options);
    live.runUntil(0.5);
    live.input({ ...param("sheet", "rows", 6), T: 0.7 });
    between(live, composed);
    live.runUntil(1.5);
    assert.deepEqual([live.params("sheet").rows, live.state("sheet").rows], [6, 6], what);
    sameAgain(composed, options, live, 1.5);
  }
});

test("review 3-4 (held): an edit before the first instant: a value that does not start is refused and leaves nothing, one that does is in force at the instant at 0", () => {
  const { composed, options } = desk();
  const live = createRun(composed, options);
  const before = whole(live);
  for (const v of [13, 7, 5]) {
    assert.equal(live.refusal(param("sheet", "rows", v))?.diagnostics[0].code, "N017", `asked: ${v}`);
    assert.throws(() => live.inputNow(param("sheet", "rows", v)), isRefusal("N017"), `sent: ${v}`);
    assert.throws(() => live.input({ ...param("sheet", "rows", v), T: 0 }), isRefusal("N017"), `logged at 0: ${v}`);
  }
  assert.equal(whole(live), before, "refused: the run is as it began, its checkpoints too");
  assert.equal(live.checkpoints.length, 1);
  live.inputNow(param("sheet", "rows", 8));
  live.runUntil(0.5);
  assert.deepEqual([live.params("sheet").rows, live.state("sheet").rows], [8, 8]);
  sameAgain(composed, options, live, 0.5);
  // a log handed to createRun with such a value at 0 is refused there, with the code
  assert.throws(() => createRun(composed, { ...options, inputs: [{ ...param("sheet", "rows", 13), T: 0 }] }), isRefusal("N017"));
});

// FINDING E (low). The host's build is the host's code: `build(part, params)` may give any object. The run checks only that
// it is one (`built === null || typeof built !== "object"`). The shapes a careless host gives (an empty object, an array,
// a record with no reads, an unknown construct) are all answered N017: held. Only a record kit/build cannot key (a
// cycle, a bigint: partKey in trialBuild) throws a plain error out of run.refusal and run.inputNow. The contract is a code and a sentence (N017: "gave no record, or gave a record the run cannot put in
// force").
const ODD = {
  "an empty object": () => ({}),
  "an array": () => [],
  "a record whose params is a number": (r) => ({ ...r, params: 5 }),
  "a record with no reads": (r) => { const { reads: _reads, ...rest } = r; return rest; },
  "a record whose construct is unknown": (r) => ({ ...r, construct: "nope" }),
  "a record that cannot be keyed (a cycle)": (r) => { const x = { ...r }; x.self = x; return x; },
  "a record that cannot be keyed (a bigint)": (r) => ({ ...r, size: 10n }),
};
for (const [what, odd] of Object.entries(ODD)) {
  test(`review 3-5: a host build that gives ${what} for a value is a refusal with a code (N017), asked, sent and applied behind a waiting input: never a plain throw`, () => {
    const base = desk();
    const build = (part, values) => (part === "sheet" && values.rows === 6 ? odd(base.options.build(part, values)) : base.options.build(part, values));
    const options = { ...base.options, build };
    const live = createRun(base.composed, options);
    live.runUntil(0.5);
    const before = whole(live);
    /** @type {string[]} */
    const escaped = [];
    const guarded = (label, f) => { try { return f(); } catch (e) { if (!(e instanceof RunError)) escaped.push(`${label}: ${e?.constructor?.name}: ${e?.message}`); return e; } };
    const said = guarded("refusal", () => live.refusal(param("sheet", "rows", 6)));
    const sent = guarded("inputNow", () => live.inputNow(param("sheet", "rows", 6)));
    assert.deepEqual(escaped, [], "asked and sent");
    // either answer is a contract: refused with N017 and the run unchanged, or taken with the value and its build
    if (said) {
      assert.equal(said.diagnostics?.[0]?.code, "N017");
      assert.equal(isRefusal("N017")(sent), true, "the call refuses what the question refuses");
      assert.equal(whole(live), before, "refused: the run unchanged");
    } else assert.equal(live.params("sheet").rows, 6, "taken");
    // behind a waiting input of the part it is judged as it applies: a note, never a throw out of runUntil
    const late = createRun(base.composed, options);
    late.runUntil(0.5);
    late.input({ ...param("sheet", "gain", 2), T: 0.6 });
    late.input({ ...param("sheet", "rows", 6), T: 0.7 });
    guarded("runUntil", () => late.runUntil(1));
    assert.deepEqual(escaped, [], "applied");
    if (said) {
      assert.deepEqual(late.diagnostics.map((d) => [d.code, d.param]), [["N017", "rows"]]);
      assert.deepEqual(late.params("sheet"), { rows: 3, gain: 2 });
    }
    guarded("runUntil again", () => late.runUntil(1.5));
    assert.deepEqual(escaped, [], "and the run goes on");
  });
}

// FINDING A. A param wire's input is stamped with the instant that made it and applied right after it. Live, its
// record is built by the feed after that instant and started as it applies, so one that does not start is logged and
// noted N017. A run from that log (a replay, a restart) hands the entry to the log's check before any instant: at
// stamp 0 nothing comes before it (nothingBefore), so the check starts the record on a trial and refuses the entry,
// and createRun throws N017 on a log the live run wrote.
/** A producer whose output is 13 from its first step, wired to sheet.param.rows. @param {number} first */
function wired(first) {
  const P = tiny("lfo", { state: { n: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "n" } } } },
    { clock: () => ({ tick: 1 / 4 }), init: () => ({ n: 3 }), step: (s) => ({ n: s.n === 3 ? first : s.n }) });
  const T = tiny("table", { state: { rows: "f64", t: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { param: PARAM } },
    { clock: () => ({ tick: 1 / 4 }), init: (r) => { if (r.size === 13) throw new Error("13 rows do not start"); return { rows: r.size ?? -1, t: 0 }; }, step: (s) => ({ rows: s.rows, t: s.t + 1 }) });
  const sheet = ($) => T.grammar("sheet").param("rows", { value: 3, min: 1, max: 99 }).size($.rows);
  const a = P.grammar("a"), b = T.grammar("sheet").param("rows", { value: 3, min: 1, max: 99 }).size(3);
  const c = compose("w").part(a).part(b).wire(a.out.v, b.param.rows).build({ runtimes: [P.runtime, T.runtime] });
  const composed = { ...c, parts: c.parts.map((p) => (p.name === "sheet" ? { ...p, record: runProgram(sheet).record } : p)) };
  return { composed, options: { runtimes: [P.runtime, T.runtime], checkpointEvery: 0.25, build: (_p, values) => runProgram(sheet, { values }).record } };
}

test("review 3-6 (held): a param wire's value at the first instant that builds and starts replays", () => {
  const { composed, options } = wired(8);
  const live = createRun(composed, options);
  live.runUntil(1);
  assert.deepEqual([live.params("sheet").rows, live.state("sheet").rows], [8, 8]);
  assert.deepEqual(live.log.inputs.map((e) => [e.T, e.wire, e.value]), [["0", "a.out.v", 8]]);
  assert.equal(replay(composed, options, JSON.parse(JSON.stringify(live.record()))).ok, true);
});

test("review 3-6: a param wire's value at the first instant whose record does not start is logged and noted live, and the replay and a restart from that log run as the live run did", () => {
  const { composed, options } = wired(13);
  const live = createRun(composed, options);
  live.runUntil(1);
  assert.deepEqual([live.params("sheet").rows, live.state("sheet").rows], [3, 3], "not applied: the part keeps its params and its build");
  assert.deepEqual(live.diagnostics.map((d) => [d.code, d.part, d.T]), [["N017", "sheet", "0"]]);
  assert.deepEqual(live.log.inputs.map((e) => [e.T, e.wire, e.value]), [["0", "a.out.v", 13]], "the log holds the wire's input, stamped with the instant that made it");
  const r = replay(composed, options, JSON.parse(JSON.stringify(live.record())));
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
  assert.deepEqual(r.run.diagnostics, live.diagnostics);
  const again = createRun(composed, { ...options, inputs: JSON.parse(JSON.stringify(live.log.inputs)) });
  again.runUntil(1);
  assert.deepEqual(again.hashes, live.hashes);
  // and a rewind to the start runs the same log again
  live.rewind(0);
  live.runUntil(1);
  assert.deepEqual(live.diagnostics.map((d) => [d.code, d.part, d.T]), [["N017", "sheet", "0"]]);
});

// FINDING C. run.refusal keeps a value's answer while the part's params and record stand and nothing but frames is
// logged. Since a08c57c the answer includes starting the record (init on a trial copy, with a copy of the part's
// stream as it stands), and instants move that stream without clearing what was kept: where an init's fit depends on
// its draws, the question answers from an earlier stream and the call from the stream now.
test("review 3-7: what run.refusal keeps of a started record is not read once an instant has moved the part's stream: the question and the call agree", () => {
  // an init that fails on a draw under 1/2: a table that samples its rows, say
  let draws = [];
  const init = (r, ctx) => { const x = ctx.rng(); draws.push(x); if (r.size === 6 && x < 0.5) throw new Error("the sample is empty"); return { rows: r.size ?? -1, first: x, t: 0 }; };
  const base = desk({ init });
  // the step draws, so the stream moves at every instant
  const T = base.options.runtimes[0];
  const stepped = { ...T, step: (s, ctx) => ({ rows: s.rows, first: ctx.rng(), t: s.t + 1 }) };
  const options = { ...base.options, runtimes: [stepped, base.options.runtimes[1]] };
  const live = createRun(base.composed, options);
  let disagreed = null;
  for (let k = 0; k < 40 && !disagreed; k++) {
    live.runUntil(0.25 * k);
    const asked = live.refusal(param("sheet", "rows", 6))?.diagnostics[0].code ?? null;
    // the call itself, made on a run restarted from the same log and stood at the same T, so the live run can go on
    const fresh = createRun(base.composed, { ...options, inputs: live.log.inputs });
    fresh.advance(live.T);
    let now = null;
    try { fresh.inputNow(param("sheet", "rows", 6)); } catch (e) { if (!(e instanceof RunError)) throw e; now = e.diagnostics[0].code; }
    if (asked !== now) disagreed = { at: 0.25 * k, asked, now };
  }
  assert.equal(disagreed, null, "run.refusal answered from what it kept before the stream moved");
});

// FINDING F (older than the reviewed commits): a param wire into a
// build-time param in a run given no build is refused per input, and the wire's own input is one.
test("review 3-8: a param wire into a build-time param, in a run given no build, does not throw out of the instant that makes its input", () => {
  const { composed, options } = wired(8);
  const { build: _build, ...rest } = options;
  /** @type {unknown} */
  let threw = null;
  let live;
  try { live = createRun(composed, rest); live.runUntil(1); } catch (e) { threw = e; }
  if (threw) assert.equal(threw instanceof RunError, true, `a plain throw: ${threw}`);
  // refused at createRun, or noted (N010) and the run goes on: either is a code and a sentence; a RunError out of
  // runUntil is neither (the run is left mid-instant)
  assert.equal(live !== undefined && threw !== null, false, `createRun took the record and runUntil threw: ${threw?.message}`);
});

// ---- the fixes' own tests (issue 17VQjR): what each fix must leave working, and what the probes above do not pin ----

test("17VQjR A: a param input no wire made, stamped 0 in a log handed to createRun, is still judged there: one whose record does not start is refused (N017), beside a wire into the same param", () => {
  const { composed, options } = wired(8);
  assert.throws(() => createRun(composed, { ...options, inputs: [{ ...param("sheet", "rows", 13), T: 0 }] }), isRefusal("N017"));
  // and one that starts is logged and in force at the first instant, until the wire sets its own value after it
  const ok = createRun(composed, { ...options, inputs: [{ ...param("sheet", "rows", 6), T: 0 }] });
  assert.equal(ok.params("sheet").rows, 3, "not yet applied");
  ok.runUntil(0);
  assert.deepEqual(ok.builds.map((b) => b.ok), [true, true], "the host's 6, then the wire's 8");
  assert.deepEqual(ok.diagnostics, []);
});

test("17VQjR C: what run.refusal keeps still serves a judge that asks at every instant while the part's stream stands, and is asked again once the stream has moved", () => {
  for (const draws of [false, true]) {
    const base = desk();
    const T = base.options.runtimes[0];
    const options = { ...base.options, runtimes: [{ ...T, step: (s, ctx) => ({ rows: s.rows, first: draws ? ctx.rng() : s.first, t: s.t + 1 }) }, base.options.runtimes[1]] };
    const live = createRun(base.composed, options);
    for (let k = 0; k < 6; k++) {
      live.runUntil(0.25 * k);
      for (let again = 0; again < 3; again++) assert.equal(live.refusal(param("sheet", "rows", 6)), null);
      assert.equal(live.refusal(param("sheet", "rows", 13))?.diagnostics[0].code, "N017");
    }
    const asked = (rows) => base.calls.filter((c) => c.part === "sheet" && c.rows === rows).length;
    // a stream that stands: each value built once in all; one that moves: once an instant, however often it is asked
    assert.deepEqual([asked(6), asked(13)], draws ? [6, 6] : [1, 1], draws ? "the step draws" : "the step draws nothing");
    assert.deepEqual([live.diagnostics, live.builds, live.log.inputs], [[], [], []], "a question leaves no trace");
  }
});

test("17VQjR E: a rebuild input whose record cannot be keyed is a failed rebuild, not a throw out of the instant: the part keeps its build", () => {
  for (const odd of [(r) => { const x = { ...r }; x.self = x; return x; }, (r) => ({ ...r, size: 10n })]) {
    const { composed, options } = desk();
    const live = createRun(composed, options);
    live.runUntil(0.5);
    const key = live.key("sheet");
    live.input({ kind: "rebuild", part: "sheet", record: odd(composed.parts[0].record), T: 0.6 });
    live.runUntil(1);
    assert.deepEqual([live.builds.map((b) => b.ok), live.key("sheet"), live.state("sheet").rows], [[false], key, 3]);
    assert.match(live.builds[0].diagnostics[0].message, /cannot be keyed/);
    // what must still work: a record that can be keyed rebuilds
    live.inputNow(param("sheet", "rows", 6));
    assert.equal(live.state("sheet").rows, 6);
  }
});

test("17VQjR F: a param wire into a build-time param, in a run given no build, is noted N010 once per value and never logged; the run goes on, a run-time param's wire still sets, and a host's own such input is refused as before", () => {
  const { composed, options } = wired(8);
  const { build: _build, ...rest } = options;
  const live = createRun(composed, rest);
  live.runUntil(1);
  assert.deepEqual(live.diagnostics.map((d) => [d.code, d.part, d.T]), [["N010", "sheet", "0"]], "once, not at every instant the wire holds the value");
  assert.match(live.diagnostics[0].message, /^a\.out\.v → sheet\.param\.rows: sheet\.\$\.rows is read at build time.*the run was given no build\(part, params\), so the wire does not set it; sheet keeps its build$/);
  assert.deepEqual([live.log.inputs, live.params("sheet"), live.state("sheet").rows, live.state("sheet").t], [[], { rows: 3 }, 3, 5]);
  assert.throws(() => live.input(param("sheet", "rows", 8)), isRefusal("N010"), "a host's input: refused as it is logged");
  assert.equal(live.refusal(param("sheet", "rows", 8))?.diagnostics[0].code, "N010");
  const r = replay(composed, rest, JSON.parse(JSON.stringify(live.record())));
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
  assert.deepEqual(r.run.diagnostics, live.diagnostics);
  live.rewind(0.5);
  live.runUntil(1);
  assert.deepEqual(live.diagnostics.map((d) => [d.code, d.T]), [["N010", "0"]], "a rewind notes nothing again");
});
