// @ts-nocheck: the fixture Grammars are built at run time, so their builder chains are untyped.
// Probes from the independent review of f196518 (the run refuses a build-time param input the part does not build
// with, N017, and answers run.refusal). Each test is a finding's reproduction; a skipped one is a finding filed and
// not fixed, and its skip reason names it.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, RunError, replay } from "../index.js";
import { run as runProgram, name, data } from "../../define/index.js";
import { compose } from "../../compose/index.js";
import { tiny } from "./helpers.js";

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
  const c = compose("c").part(g("box").param("speed", { value: 1, min: 0, max: 4 }).size(6)).build({ runtimes: [W.runtime] });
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
  const composed0 = compose("w").part(a).part(b).wire(a.out.v, b.param.level).build({ runtimes });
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
test("review 3: a build-time edit whose record does not start leaves the part's params as they were", { skip: "finding 3 of the review of f196518, to file: a param whose rebuild fails after the host's build gave a record stays set under the old build" }, () => {
  const { composed, options } = boxed();
  const live = createRun(composed, options);
  live.runUntil(0.5);
  // n = 6.5 fits 1..9 and builds a record of size 13, whose init throws
  live.inputNow(param("n", 6.5));
  assert.equal(live.builds.at(-1).ok, false, "the rebuild failed");
  assert.equal(live.state("box").size, 6, "the build in force is n = 3's");
  assert.equal(live.params("box").n, 3, "and so is the param: never in $ under a build made without it");
});

// Finding 4 (to file, a decision): an edit stamped ahead is built under the params of now and refused, though a host
// may yet log an input stamped before it that changes them. Before f196518 both orders of logging gave one run; now
// the order decides whether the edit is taken. N008 has the same shape (judged against what is logged so far), so
// this may be the intended rule; then README's "when what it will build under is what stands then" should say that
// what is logged later is not counted.
test("review 4: two inputs logged in either order give the same run", { skip: "finding 4 of the review of f196518, to file: a build-time edit stamped ahead is refused by the params of now, before an input logged later and stamped earlier can change them" }, () => {
  const { composed, options } = boxed();
  const inOrder = createRun(composed, options);
  inOrder.runUntil(0.5);
  inOrder.input({ ...param("speed", 2), T: 0.6 });
  inOrder.input({ ...param("n", 5), T: 0.7 });
  inOrder.runUntil(1);
  assert.deepEqual(inOrder.params("box"), { n: 5, speed: 2 });
  const reversed = createRun(composed, options);
  reversed.runUntil(0.5);
  reversed.input({ ...param("n", 5), T: 0.7 });
  reversed.input({ ...param("speed", 2), T: 0.6 });
  reversed.runUntil(1);
  assert.deepEqual(reversed.params("box"), { n: 5, speed: 2 });
  assert.deepEqual(reversed.hashes, inOrder.hashes);
});

// Sound, kept as a regression test: after run.step() a param wire's input stands in the log, not yet applied, so a
// host's build-time edit of that part cannot be judged when it is logged (README's "every input a host logs through
// inputNow is such a one" does not hold here). It is noted and not applied, the same in a replay and across a rewind.
test("review: after a step, a host's edit behind a param wire's pending input is judged as it applies, and the replay and a rewind agree", () => {
  const P = tiny("prods", { state: { n: "f64" }, inputs: false, ports: { out: { v: { seam: "f64", from: "n" } } } },
    { clock: () => ({ tick: 1 / 10 }), init: () => ({ n: 0 }), step: (s) => ({ n: Math.min(s.n + 1, 3) }) });
  const C = tiny("conss", { state: { built: "f64" }, inputs: false, ports: { out: {}, in: {} } },
    { clock: () => ({ tick: 1 / 10 }), init: (r) => ({ built: r.size ?? -1 }), step: (s) => s });
  const program = ($) => C.grammar("b").param("level", { value: 0 }).param("other", { value: 1 }).size($.other * 10);
  const a = P.grammar("a"), b = program({ level: 0, other: 1 });
  const runtimes = [P.runtime, C.runtime];
  const composed0 = compose("w").part(a).part(b).wire(a.out.v, b.param.level).build({ runtimes });
  const build = (_p, values) => {
    if (values.other === 7) throw new Error("other may not be 7");
    return runProgram(program, { values }).record;
  };
  const composed = { ...composed0, parts: composed0.parts.map((p) => (p.name === "b" ? { ...p, record: build("b", {}) } : p)) };
  const options = { runtimes, build, checkpointEvery: 0.1 };
  const live = createRun(composed, options);
  live.step();
  live.step();
  assert.equal(live.log.inputs.at(-1).wire, "a.out.v", "the wire's input of the last instant is pending");
  const edit = { kind: "param", part: "b", name: "other", value: 7 };
  assert.equal(live.refusal(edit), null, "the question and the call agree: it is logged");
  assert.doesNotThrow(() => live.inputNow(edit));
  assert.deepEqual(live.diagnostics.map((d) => d.code), ["N017"]);
  assert.equal(live.params("b").other, 1);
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
  const composed0 = compose("w").part(a).part(b).wire(a.out.v, b.param.level).build({ runtimes });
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
