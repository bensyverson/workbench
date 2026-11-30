// @ts-nocheck: the fixture Grammars are built at run time, so their builder chains are untyped.
// Probes from the independent review of f196518 (the run refuses a build-time param input the part does not build
// with, N017, and answers run.refusal). Each test is a finding's reproduction; a skipped one is a finding filed and
// not fixed, and its skip reason names it.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, RunError, replay } from "../index.js";
import { run as runProgram, name, data } from "../../define/index.js";
import { workbench } from "../../workbench/index.js";
import { tiny, composedFrom } from "./helpers.js";

const PARAM = { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" };
const isRefusal = (code) => (e) => e instanceof RunError && e.diagnostics.length === 1 && e.diagnostics[0].code === code;
const param = (n, value) => ({ kind: "param", part: "box", name: n, value });

/**
 * A part `box` with an Event input `e`, a build-time param `n` (its size is twice it) and a run-time param `speed`.
 * A record of size 13 (n = 6.5) builds and does not start: its init throws.
 */
function boxed() {
  const W = tiny("w", { state: { size: "f64", t: "f64", got: "f64" }, inputs: false, ports: { out: {}, in: { e: { seam: "Event<{ n: f64 }>" } } }, slots: { param: PARAM } }, {
    clock: () => ({ tick: 1 / 4 }),
    init: (r) => { if (r.size === 13) throw new Error("size 13 does not start"); return { size: r.size ?? -1, t: 0, got: 0 }; },
    step: (s, ctx) => ({ size: s.size, t: s.t + ctx.dt * ctx.params.speed, got: s.got + ctx.inputs.e.length }),
    events: { in: { e: 8 } },
  });
  const g = W.grammar;
  const program = ($) => g("box").param("n", { value: 3, min: 1, max: 9 }).param("speed", { value: 1, min: 0, max: 4 }).size($.n * 2);
  const c = composedFrom(workbench("c").part(g("box").param("speed", { value: 1, min: 0, max: 4 }).size(6)).show("state"));
  const composed = { ...c, parts: [{ ...c.parts[0], record: runProgram(program).record }] };
  /** Refuses n = 7 always, and n = 5 unless speed is 2. */
  const build = (_part, values) => {
    if (values.n === 7) throw new Error("n may not be 7");
    if (values.n === 5 && values.speed !== 2) throw new Error("n may be 5 only at speed 2");
    return runProgram(program, { values }).record;
  };
  return { composed, options: { runtimes: [W.runtime], checkpointEvery: 0.25, build } };
}

// Finding 1 (fixed): the log's check put off the build for ANY input pending for the part, an `in` or a pointer
// input included, though neither can change what a param edit builds under (the part's params and its record). kit/page
// stamps a Control's and a pointer's input ahead of T (page.js's logInput), so on a page a pending pointer input to the
// part turned the refusal of the next wb-param (a RunError the host shows, and no write-back) into a note in
// run.diagnostics and a call that returned as if it were logged and applied: session.setParam gave [], and a commit
// went on to write the refused value into the text.
test("review 1: an in input pending for the part does not put off the build: the edit is still refused when it is logged, and run.refusal says so", () => {
  const { composed, options } = boxed();
  const live = createRun(composed, options);
  live.runUntil(0.5);
  // stamped where inputNow stamps the next input (the first millisecond after T), and not applied yet
  live.input({ kind: "in", part: "box", name: "e", value: { n: 1 }, T: 0.501 });
  assert.equal(live.log.inputs.length, 1);
  const logged = JSON.stringify(live.log);
  assert.equal(live.refusal(param("n", 7))?.diagnostics[0].code, "N017", "the question");
  assert.throws(() => live.inputNow(param("n", 7)), isRefusal("N017"), "the call");
  assert.equal(JSON.stringify(live.log), logged, "not logged");
  assert.deepEqual(live.diagnostics, []);
  // what must still work: a value that builds, behind the same pending input, built once and applied
  live.inputNow(param("n", 4));
  assert.equal(live.state("box").size, 8);
  live.runUntil(1);
  assert.equal(live.state("box").got, 1, "the in input was delivered");
  assert.equal(replay(composed, options, live.record()).ok, true);
});

test("review 1: a param or a rebuild pending for the part still puts the build off: what it builds under is theirs to change", () => {
  const { composed, options } = boxed();
  const live = createRun(composed, options);
  live.runUntil(0.5);
  // n = 5 builds only at speed 2, which the input logged before it sets
  live.input({ ...param("speed", 2), T: 0.6 });
  assert.equal(live.refusal({ ...param("n", 5), T: 0.7 }), null);
  live.input({ ...param("n", 5), T: 0.7 });
  live.runUntil(1);
  assert.deepEqual(live.params("box"), { n: 5, speed: 2 });
  assert.equal(live.state("box").size, 10);
  assert.deepEqual(live.diagnostics, []);
  assert.equal(replay(composed, options, live.record()).ok, true);
});

/**
 * A producer `a` on display frames whose output `v` counts up to 20, wired to `b.param.level` (run time); `b`'s
 * `other` is read at build time, and 5 builds only at level 20.
 */
function framed() {
  const P = tiny("prodf", { state: { n: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "n" } } } },
    { clock: () => ({ frame: true }), init: () => ({ n: 0 }), step: (s) => ({ n: Math.min(s.n + 1, 20) }) });
  const C = tiny("consf", { state: { built: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: () => ({ frame: true }), init: (r) => ({ built: r.size ?? -1 }), step: (s) => s });
  const program = ($) => C.grammar("b").param("level", { value: 0 }).param("other", { value: 1 }).size($.other * 10);
  const a = P.grammar("a"), b = program({ level: 0, other: 1 });
  const runtimes = [P.runtime, C.runtime];
  const composed0 = composedFrom(workbench("w").part(a).part(b).wire(a.out.v, b.param.level).show("state"));
  const build = (_p, values) => {
    if (values.other === 5 && values.level !== 20) throw new Error("other may be 5 only at level 20");
    return runProgram(program, { values }).record;
  };
  const composed = { ...composed0, parts: composed0.parts.map((p) => (p.name === "b" ? { ...p, record: build("b", {}) } : p)) };
  return { composed, options: { runtimes, build, frames: "display", catchUp: 0.1, dev: false } };
}

// Finding 2 (fixed): the rule is that an edit of a part a param wire also sets is built when it is logged only when
// no instant comes before its stamp. The check asked the next instant, and a display run waiting on its next frame has
// none yet (nextInstant is null), though every frame logged from here to the stamp is one. So an edit stamped ahead
// was built under the params of now and refused, where the same entry in a log handed to createRun builds and applies.
test("review 2: a display run waiting on its next frame does not refuse an edit stamped ahead that the frames before its stamp make buildable", () => {
  const edit = { kind: "param", part: "b", name: "other", value: 5 };
  // the same input, handed as a log: by 0.5 the wire has set level to 20, and it builds
  const { composed, options } = framed();
  const handed = createRun(composed, { ...options, inputs: [{ ...edit, T: 0.5 }] });
  handed.runUntil(0.6);
  assert.deepEqual(handed.params("b"), { level: 20, other: 5 });
  // logged live at 0.1, with level at 7 or so and no frame logged past 0.1 yet
  const live = createRun(composed, options);
  live.runUntil(0.1);
  assert.equal(live.nextInstant(), null, "waiting on a frame");
  assert.ok(live.params("b").level < 20);
  assert.equal(live.refusal({ ...edit, T: 0.5 }), null, "frames come before 0.5, and the wire sets level at each");
  assert.doesNotThrow(() => live.input({ ...edit, T: 0.5 }));
  live.runUntil(0.6);
  assert.deepEqual(live.params("b"), { level: 20, other: 5 });
  assert.deepEqual(live.state("b"), { built: 50 });
  assert.deepEqual(live.diagnostics, []);
  // what must still be refused: one that applies at once, under the level of now
  const atOnce = createRun(composed, options).runUntil(0.1);
  assert.equal(atOnce.refusal(edit)?.diagnostics[0].code, "N017", "the question with no T answers as inputNow does: no frame comes before it");
  assert.throws(() => atOnce.inputNow(edit), isRefusal("N017"));
});

// Finding 3 (to file): kit/run/README.md says of N017 "no value is ever in `$` under a build made without it". It
// holds for a build that throws or gives no record. A build that gives a record the run then cannot put in force (it
// does not lower, its clock does not read, its re-plan fails, its init throws) still leaves the value in `$` under
// the build before it: the param is set before `rebuild`, and a failed rebuild returns with it set. run.refusal says
// null for such a value, so the view check (W009) passes it. This is issue j1ANbZ's symptom ("the run keeps the new
// param value with the old build") for the builds the fix does not reach; older than f196518, which changed the
// lines and the doc that now claims otherwise.
test("review 3: a build-time edit whose record does not start leaves the part's params as they were: noted N017 as it applies, the same in a replay, a restart and a rewind", () => {
  const { composed, options } = boxed();
  const live = createRun(composed, options);
  live.runUntil(0.5);
  // n = 6.5 fits 1..9 and builds a record of size 13, whose init throws. Behind a param input of the part still
  // waiting in the log it cannot be judged when it is logged, so it is built, and started, as it applies
  live.input({ ...param("speed", 2), T: 0.6 });
  live.input({ ...param("n", 6.5), T: 0.7 });
  live.runUntil(1);
  assert.equal(live.builds.length, 1);
  assert.equal(live.builds[0].ok, false, "the rebuild failed, and its event says so");
  assert.equal(live.state("box").size, 6, "the build in force is n = 3's");
  assert.deepEqual(live.params("box"), { n: 3, speed: 2 }, "and so is the param: never in $ under a build made without it");
  assert.deepEqual(live.diagnostics.map((d) => [d.code, d.part, d.T]), [["N017", "box", "7/10"]]);
  assert.match(live.diagnostics[0].message, /box\.\$\.n is read at build time, and box does not build with 6\.5: the record its build gave does not start \(N004 .*size 13 does not start.*not applied; box keeps its params and its build/);
  // a rewind to before the input (it applies again) and to after it (a checkpoint holds what it left)
  const whole = () => JSON.stringify({ hashes: live.hashes, diagnostics: live.diagnostics, builds: live.builds, params: live.params("box"), state: live.state("box") });
  const was = whole();
  for (const t of [0.72, 0.8]) {
    live.rewind(t);
    assert.deepEqual(live.params("box"), { n: 3, speed: 2 }, `rewound to ${t}`);
    live.runUntil(1);
    assert.equal(whole(), was, `rewound to ${t}`);
  }
  // a later rebuild takes the record's declared value for a param nothing has set: the failed edit did not set n
  const record = structuredClone(composed.parts[0].record);
  record.params.n.value = 4;
  live.inputNow({ kind: "rebuild", part: "box", record });
  assert.equal(live.params("box").n, 4, "n was never set, so the record's new declared value reaches $");
  live.runUntil(1.5);
  const r = replay(composed, options, JSON.parse(JSON.stringify(live.record())));
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
  assert.deepEqual(r.run.diagnostics, live.diagnostics);
  assert.deepEqual(r.run.params("box"), live.params("box"));
  const again = createRun(composed, { ...options, inputs: live.log.inputs });
  again.runUntil(1.5);
  assert.deepEqual(again.hashes, live.hashes);
  assert.deepEqual(again.params("box"), live.params("box"));
  assert.deepEqual(again.diagnostics, live.diagnostics);
  // what must still work: a value whose record starts, behind the same waiting input
  const ok = createRun(composed, options);
  ok.runUntil(0.5);
  ok.input({ ...param("speed", 2), T: 0.6 });
  ok.input({ ...param("n", 4), T: 0.7 });
  ok.runUntil(1);
  assert.deepEqual(ok.params("box"), { n: 4, speed: 2 });
  assert.equal(ok.state("box").size, 8);
  assert.deepEqual(ok.diagnostics, []);
});

test("review 3: a build-time edit whose record does not start is refused when it is logged, when nothing comes before it, and run.refusal says so: N017, the run unchanged", () => {
  const { composed, options } = boxed();
  const calls = [];
  const build = (part, values) => { calls.push({ ...values }); return options.build(part, values); };
  for (const send of ["input", "inputNow"]) {
    const live = createRun(composed, { ...options, build });
    live.runUntil(0.5);
    const before = JSON.stringify({ record: live.record(), params: live.params("box"), state: live.state("box"), key: live.key("box"), revision: live.revision, diagnostics: live.diagnostics, jumps: live.jumps, next: live.nextInstant(), composed: live.composed.parts[0].record });
    const whole = () => JSON.stringify({ record: live.record(), params: live.params("box"), state: live.state("box"), key: live.key("box"), revision: live.revision, diagnostics: live.diagnostics, jumps: live.jumps, next: live.nextInstant(), composed: live.composed.parts[0].record });
    // past the next instant the record is built and not started (the part steps before then), and that answer is
    // not the one for a stamp nothing comes before
    assert.equal(live.refusal({ ...param("n", 6.5), T: 1.1 }), null, "logged, and judged as it applies");
    // the question is asked at the stamp the call will give: inputNow's, or input's (the next instant, 0.75)
    const said = live.refusal(send === "input" ? { ...param("n", 6.5), T: 0.75 } : param("n", 6.5));
    assert.equal(said?.diagnostics[0].code, "N017", `${send}: the question`);
    assert.match(said.message, /does not build with 6\.5: the record its build gave does not start \(N004 .*size 13 does not start.*not logged and the run is unchanged/);
    assert.equal(whole(), before, "asking changes nothing");
    assert.throws(() => live[send](param("n", 6.5)), (x) => isRefusal("N017")(x) && x.message === said.message, send);
    assert.equal(whole(), before, `${send}: refused, so the log, the hashes, the build events, the params, the state and T are as they were`);
    // what must still work: a value whose record starts, built once and started once
    calls.length = 0;
    live[send](param("n", 4));
    live.runUntil(1);
    assert.deepEqual(calls, [{ n: 4, speed: 1 }], `${send}: built once`);
    assert.deepEqual(live.params("box"), { n: 4, speed: 1 });
    assert.equal(live.state("box").size, 8);
    assert.equal(live.builds.length, 1);
    assert.equal(replay(composed, options, live.record()).ok, true);
  }
});

// Finding 4 (a decision, documented in kit/run/README.md under run.input): an edit stamped ahead is judged by what is
// logged when it is logged. A host may yet log an input stamped before it that changes what it builds under; that
// input is not counted, so the order of logging decides whether the edit is taken. N008 has the same shape. Judging
// only as it applies would make both orders one run, and no host could then be told, before it writes a value back,
// that the value is refused. What the run itself will put before the stamp (its instants, a display run's frames) is
// counted: test/param-judge-sweep.test.js.
test("review 4: an edit stamped ahead is judged by what is logged when it is logged: an input logged later with an earlier stamp is not counted, so the order of logging decides", () => {
  const { composed, options } = boxed();
  // n = 5 builds only at speed 2
  const inOrder = createRun(composed, options);
  inOrder.runUntil(0.5);
  inOrder.input({ ...param("speed", 2), T: 0.6 });
  inOrder.input({ ...param("n", 5), T: 0.7 });
  inOrder.runUntil(1);
  assert.deepEqual(inOrder.params("box"), { n: 5, speed: 2 });
  const reversed = createRun(composed, options);
  reversed.runUntil(0.5);
  const logged = JSON.stringify(reversed.log);
  assert.equal(reversed.refusal({ ...param("n", 5), T: 0.7 })?.diagnostics[0].code, "N017", "judged under speed 1, which is what stands and all the log holds");
  assert.throws(() => reversed.input({ ...param("n", 5), T: 0.7 }), isRefusal("N017"));
  assert.equal(JSON.stringify(reversed.log), logged, "refused, so not logged");
  // what must still work: once the earlier input is logged, the edit is taken, and the run is the in-order one
  reversed.input({ ...param("speed", 2), T: 0.6 });
  reversed.input({ ...param("n", 5), T: 0.7 });
  reversed.runUntil(1);
  assert.deepEqual(reversed.params("box"), { n: 5, speed: 2 });
  assert.deepEqual(reversed.hashes, inOrder.hashes);
  // the mirror: an edit taken under what stood, then undercut by an input logged later and stamped earlier, is judged
  // again as it applies: not applied and noted, the same in a replay
  const undercut = createRun(composed, options);
  undercut.runUntil(0.5);
  undercut.inputNow(param("speed", 2));
  undercut.input({ ...param("n", 5), T: 0.7 });
  undercut.input({ ...param("speed", 1), T: 0.6 });
  undercut.runUntil(1);
  assert.deepEqual(undercut.params("box"), { n: 3, speed: 1 });
  assert.deepEqual(undercut.diagnostics.map((d) => [d.code, d.T]), [["N017", "7/10"]]);
  assert.equal(replay(composed, options, undercut.record()).ok, true);
});

// Finding 7 (a surviving mutant: `judged` keyed by the value alone): what run.refusal keeps is an answer for a param
// and a value. A press with two params read at build time, where 5 is a stroke the build takes and a gap it refuses.
test("review 7: what run.refusal keeps for one param's value does not answer for another param's same value", () => {
  const W = tiny("press", { state: { size: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { param: PARAM } },
    { clock: () => ({ tick: 1 / 4 }), init: (r) => ({ size: r.size ?? -1 }), step: (s) => s });
  const program = ($) => W.grammar("ram").param("stroke", { value: 3, min: 1, max: 9 }).param("gap", { value: 2, min: 1, max: 9 }).size($.stroke * 10 + $.gap);
  const c = composedFrom(workbench("c").part(W.grammar("ram").size(32)).show("state"));
  const calls = [];
  const build = (_part, values) => { calls.push({ ...values }); if (values.gap === 5) throw new Error("a gap of 5 jams"); return runProgram(program, { values }).record; };
  const composed = { ...c, parts: [{ ...c.parts[0], record: runProgram(program).record }] };
  const live = createRun(composed, { runtimes: [W.runtime], build });
  live.runUntil(0.5);
  const ask = (n, value) => live.refusal({ kind: "param", part: "ram", name: n, value })?.diagnostics[0].code ?? null;
  for (let round = 0; round < 2; round++) {
    assert.equal(ask("stroke", 5), null, "a stroke of 5 builds");
    assert.equal(ask("gap", 5), "N017", "a gap of 5 does not, though 5 was just answered for the stroke");
    assert.equal(ask("stroke", 5), null, "and the stroke's answer stands");
  }
  assert.deepEqual(calls, [{ stroke: 5, gap: 2 }, { stroke: 3, gap: 5 }], "each asked of the build once");
  // the calls agree
  assert.throws(() => live.inputNow({ kind: "param", part: "ram", name: "gap", value: 5 }), isRefusal("N017"));
  live.inputNow({ kind: "param", part: "ram", name: "stroke", value: 5 });
  assert.equal(live.state("ram").size, 52);
});

// run.step applies the input its instant's param wire made, so a host's build-time edit right after it is judged under
// the state it applies under and refused by the call, the same in a replay and across a rewind. Until 2026-11-29
// (judging an edit) the wire's input stood in the log after a step, and the edit was logged and noted as it applied.
test("review: after a step, a param wire's input is applied, a host's edit of that part is judged when it is logged, and the replay and a rewind agree", () => {
  const P = tiny("prods", { state: { n: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "n" } } } },
    { clock: () => ({ tick: 1 / 10 }), init: () => ({ n: 0 }), step: (s) => ({ n: Math.min(s.n + 1, 3) }) });
  const C = tiny("conss", { state: { built: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: () => ({ tick: 1 / 10 }), init: (r) => ({ built: r.size ?? -1 }), step: (s) => s });
  const program = ($) => C.grammar("b").param("level", { value: 0 }).param("other", { value: 1 }).size($.other * 10);
  const a = P.grammar("a"), b = program({ level: 0, other: 1 });
  const runtimes = [P.runtime, C.runtime];
  const composed0 = composedFrom(workbench("w").part(a).part(b).wire(a.out.v, b.param.level).show("state"));
  const build = (_p, values) => {
    if (values.other === 7) throw new Error("other may not be 7");
    return runProgram(program, { values }).record;
  };
  const composed = { ...composed0, parts: composed0.parts.map((p) => (p.name === "b" ? { ...p, record: build("b", {}) } : p)) };
  const options = { runtimes, build, checkpointEvery: 0.1 };
  const live = createRun(composed, options);
  live.step();
  live.step();
  assert.equal(live.log.inputs.at(-1).wire, "a.out.v");
  assert.equal(live.params("b").level, live.log.inputs.at(-1).value, "the wire's input of the last instant is applied");
  const edit = { kind: "param", part: "b", name: "other", value: 7 };
  const logged = live.log.inputs.length;
  assert.equal(live.refusal(edit)?.diagnostics[0].code, "N017");
  assert.throws(() => live.inputNow(edit), isRefusal("N017"), "the question and the call agree");
  assert.deepEqual([live.diagnostics, live.log.inputs.length, live.params("b").other], [[], logged, 1]);
  live.runUntil(0.5);
  const r = replay(composed, options, JSON.parse(JSON.stringify(live.record())));
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
  assert.deepEqual(r.run.diagnostics, live.diagnostics);
  const hashes = JSON.stringify(live.hashes), diagnostics = JSON.stringify(live.diagnostics);
  live.rewind(0.15);
  live.runUntil(0.5);
  assert.equal(JSON.stringify(live.hashes), hashes);
  assert.equal(JSON.stringify(live.diagnostics), diagnostics);
});

// Sound, and untested until now (a mutation that applies the kept record whatever stands survived the suite): the
// record an edit was built to when it was logged is applied only while the params it was built under stand. An input
// logged after it and stamped before it changes them, and the edit is then built again as it applies, as a replay
// builds it.
test("review: the record an edit was judged by is not applied once the part's params have changed under it", () => {
  const { composed, options } = boxed();
  const calls = [];
  // the record depends on both params: a build under speed 2 is 100 larger
  const build = (part, values) => { calls.push({ ...values }); const r = options.build(part, values); return values.speed === 2 ? { ...r, size: r.size + 100 } : r; };
  const live = createRun(composed, { ...options, build });
  live.runUntil(0.5);
  live.input({ ...param("n", 4), T: 0.7 });
  assert.deepEqual(calls, [{ n: 4, speed: 1 }], "built when it was logged, under speed 1");
  live.input({ ...param("speed", 2), T: 0.6 });
  live.runUntil(1);
  assert.deepEqual(calls, [{ n: 4, speed: 1 }, { n: 4, speed: 2 }], "and again as it applies, under speed 2");
  assert.equal(live.state("box").size, 108);
  assert.equal(replay(composed, { ...options, build }, live.record()).ok, true);
});

// Sound, and untested until now (two mutations of param-wires.js's `failed` survived the suite): a wire held at a
// value the part does not build with asks the host's build once while the part's params and record stand, and asks
// again once they change, so a value that builds then is set: the refusal is not kept past what it was judged under.
test("review: a wire held at a value that does not build asks the build once, and again when the part's params change", () => {
  const P = tiny("prodh", { state: { n: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "n" } } } },
    { clock: () => ({ tick: 1 / 10 }), init: () => ({ n: 0 }), step: (s) => ({ n: Math.min(s.n + 1, 2) }) });
  const C = tiny("consh", { state: { built: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: () => ({ tick: 1 / 10 }), init: (r) => ({ built: r.size ?? -1 }), step: (s) => s });
  // `level` is the wire's and read at build time; `other` is read at run time only, and level 2 builds only at other 5
  const program = ($) => C.grammar("b").param("level", { value: 0 }).param("other", { value: 1 }).size($.level * 10);
  const a = P.grammar("a"), b = program({ level: 0, other: 1 });
  const runtimes = [P.runtime, C.runtime];
  const composed0 = composedFrom(workbench("w").part(a).part(b).wire(a.out.v, b.param.level).show("state"));
  let asked = 0;
  const build = (_p, values) => {
    if (values.level === 2) { asked++; if (values.other !== 5) throw new Error("level may be 2 only at other 5"); }
    return runProgram(program, { values }).record;
  };
  const composed = { ...composed0, parts: composed0.parts.map((p) => (p.name === "b" ? { ...p, record: build("b", {}) } : p)) };
  const options = { runtimes, build, checkpointEvery: 0.1 };
  const live = createRun(composed, options);
  live.runUntil(0.55);
  assert.deepEqual(live.params("b"), { level: 1, other: 1 });
  assert.deepEqual(live.diagnostics.map((d) => d.code), ["N017"], "said once");
  assert.equal(asked, 1, "and asked once, over five instants held at 2");
  live.inputNow({ kind: "param", part: "b", name: "other", value: 5 });
  live.runUntil(1);
  assert.deepEqual(live.params("b"), { level: 2, other: 5 }, "the wire's value is set once the part builds with it");
  assert.deepEqual(live.state("b"), { built: 20 });
  assert.equal(asked, 2);
  const r = replay(composed, options, JSON.parse(JSON.stringify(live.record())));
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
});

// Finding 3, for a param wire: its input is the run's own, logged after the instant that made it. A value whose record
// does not start is not set, and the wire, still held at it, does not log it again at every instant after.
test("review 3: a wire held at a value whose record does not start sets nothing, logs it once and says so once, the same in a replay and across a rewind", () => {
  const P = tiny("gauge", { state: { n: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "n" } } } },
    { clock: () => ({ tick: 1 / 10 }), init: () => ({ n: 0 }), step: (s) => ({ n: Math.min(s.n + 1, 2) }) });
  const C = tiny("damper", { state: { built: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: () => ({ tick: 1 / 10 }), init: (r) => { if (r.size === 20) throw new Error("size 20 does not start"); return { built: r.size ?? -1 }; }, step: (s) => s });
  // `level` is the wire's and read at build time; `other` is read at run time only
  const program = ($) => C.grammar("b").param("level", { value: 0 }).param("other", { value: 1 }).size($.level * 10);
  const a = P.grammar("a"), b = program({ level: 0, other: 1 });
  const runtimes = [P.runtime, C.runtime];
  const composed0 = composedFrom(workbench("w").part(a).part(b).wire(a.out.v, b.param.level).show("state"));
  let asked = 0;
  const build = (_p, values) => { if (values.level === 2) asked++; return runProgram(program, { values }).record; };
  const composed = { ...composed0, parts: composed0.parts.map((p) => (p.name === "b" ? { ...p, record: build("b", {}) } : p)) };
  const options = { runtimes, build, checkpointEvery: 0.1 };
  const live = createRun(composed, options);
  live.runUntil(0.75);
  assert.deepEqual(live.params("b"), { level: 1, other: 1 }, "never in $ under a build made without it");
  assert.deepEqual(live.state("b"), { built: 10 });
  assert.equal(live.log.inputs.filter((e) => e.value === 2).length, 1, "logged once, over seven instants held at 2");
  assert.equal(live.builds.filter((e) => !e.ok).length, 1);
  assert.deepEqual(live.diagnostics.map((d) => d.code), ["N017"], "said once");
  assert.equal(asked, 1, "and the host's build asked once");
  assert.match(live.diagnostics[0].message, /does not build with 2: the record its build gave does not start \(N004 .*size 20 does not start/);
  const r = replay(composed, options, JSON.parse(JSON.stringify(live.record())));
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
  assert.deepEqual(r.run.diagnostics, live.diagnostics);
  assert.deepEqual(r.run.params("b"), live.params("b"));
  const whole = () => JSON.stringify({ hashes: live.hashes, diagnostics: live.diagnostics, builds: live.builds, log: live.log, params: live.params("b") });
  const was = whole();
  // a rewind to after the input that failed, and to before it
  for (const t of [0.45, 0.05]) {
    live.rewind(t);
    live.runUntil(0.75);
    assert.equal(whole(), was, `rewound to ${t}`);
  }
  // what must still work: the part's params change (a host's input), and the wire's value is asked again, once
  asked = 0;
  live.inputNow({ kind: "param", part: "b", name: "other", value: 5 });
  live.runUntil(1.25);
  assert.equal(asked, 1);
  assert.deepEqual(live.params("b"), { level: 1, other: 5 });
  assert.deepEqual(live.diagnostics.map((d) => d.code), ["N017"], "the same value: still said once");
  assert.equal(replay(composed, options, JSON.parse(JSON.stringify(live.record()))).ok, true);
});

// Suspected by the review, probed here: what run.refusal keeps for a part was bounded at 4096 answers, and starting
// over at the bound dropped them all. A check that asks about more values than that at every frame (nine range
// inputs of 511 steps each, bound to params read at build time) then found none of its answers kept at the next
// frame, and built every value at every frame.
test("review: run.refusal keeps the answers of a check that asks about nine full ranges, so a second pass over them builds nothing", () => {
  const W = tiny("loom", { state: { size: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { param: PARAM } },
    { clock: () => ({ tick: 1 / 4 }), init: (r) => ({ size: r.size ?? -1 }), step: (s) => s });
  const program = ($) => W.grammar("frame").param("pitch", { value: 3, min: 0, max: 10000 }).size($.pitch);
  const c = composedFrom(workbench("c").part(W.grammar("frame").size(3)).show("state"));
  let calls = 0;
  // one record for every pitch that builds: the test counts the questions the build is asked, not what it builds
  const record = runProgram(program).record;
  const build = (_part, values) => { calls++; if (values.pitch === 4000) throw new Error("a pitch of 4000 binds"); return record; };
  const composed = { ...c, parts: [{ ...c.parts[0], record }] };
  const live = createRun(composed, { runtimes: [W.runtime], build, dev: false });
  live.runUntil(0.5);
  const N = 9 * 511;
  for (let pass = 0; pass < 2; pass++) {
    let refused = 0;
    for (let v = 1; v <= N; v++) if (live.refusal({ kind: "param", part: "frame", name: "pitch", value: v })) refused++;
    assert.equal(refused, 1, "one value of them all does not build");
    assert.equal(calls, N, `pass ${pass + 1}: each value asked of the build once`);
  }
});

// Found while fixing issue 8hm9AK, and fixed: after an instant, each param wire's input was judged (built) under the
// part's params as they stood, though a wire's input made earlier in the same pass, for another param of the same
// part, was in the log by then and not yet applied. So the second wire's value was built without the first's. Two
// gauges that move together feed a damper whose `bore` builds only at a `level` equal to it: in log order each pair
// builds, and the feed refused each bore (N017, three times) until the gauges held still.
test("review 8: a param wire's value is built under what the log applies before it: another wire's input for the same part, made at the same instant", () => {
  const G = tiny("gauge2", { state: { n: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "n" } } } },
    { clock: () => ({ tick: 1 / 10 }), init: () => ({ n: 0 }), step: (s) => ({ n: Math.min(s.n + 1, 3) }) });
  const D = tiny("damper2", { state: { built: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: () => ({ tick: 1 / 10 }), init: (r) => ({ built: r.size ?? -1 }), step: (s) => s });
  const program = ($) => D.grammar("d").param("level", { value: 0 }).param("bore", { value: 0 }).size($.bore * 10);
  const a = G.grammar("a"), b = G.grammar("b"), d = program({ level: 0, bore: 0 });
  const runtimes = [G.runtime, D.runtime];
  const composed0 = composedFrom(workbench("w").part(a).part(b).part(d).wire(a.out.v, d.param.level).wire(b.out.v, d.param.bore).show("state"));
  const build = (_p, values) => { if (values.bore !== values.level) throw new Error("the bore builds only at its own level"); return runProgram(program, { values }).record; };
  const composed = { ...composed0, parts: composed0.parts.map((p) => (p.name === "d" ? { ...p, record: build("d", { level: 0, bore: 0 }) } : p)) };
  const live = createRun(composed, { runtimes, build, checkpointEvery: 0.1 });
  live.runUntil(0.55);
  assert.deepEqual(live.params("d"), { level: 3, bore: 3 }, "each instant's level, then its bore, builds");
  assert.deepEqual(live.state("d"), { built: 30 });
  assert.deepEqual(live.diagnostics, []);
  assert.equal(live.builds.length, 3);
  const r = replay(composed, { runtimes, build, checkpointEvery: 0.1 }, JSON.parse(JSON.stringify(live.record())));
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
  // what must still be refused: wired the other way round, the bore is made first and is built at the level before
  // it, as the log applies it. It is logged (the level's input may yet come), not applied, and said once per value
  const other = composedFrom(workbench("w").part(a).part(b).part(d).wire(b.out.v, d.param.bore).wire(a.out.v, d.param.level).show("state"));
  const late = createRun({ ...other, parts: other.parts.map((p) => (p.name === "d" ? { ...p, record: build("d", { level: 0, bore: 0 }) } : p)) }, { runtimes, build, checkpointEvery: 0.1 });
  late.runUntil(0.25);
  assert.deepEqual(late.params("d"), { level: 3, bore: 0 }, "no bore was built at the level before it");
  assert.deepEqual(late.diagnostics.map((x) => [x.code, x.T]), [["N017", "0"], ["N017", "1/10"], ["N017", "1/5"]], "once for each of 1, 2 and 3");
  late.runUntil(0.55);
  assert.deepEqual(late.params("d"), { level: 3, bore: 3 }, "and once the level holds, the bore builds");
  assert.equal(late.diagnostics.length, 3);
});
