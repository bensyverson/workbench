// @ts-nocheck: the fixture Grammar is built at run time, so its builder chains are untyped.
// A build-time param input whose value fits its declaration but whose rebuild throws (issue j1ANbZ): the host's
// Program refuses the value (a particles preset's cap of 0). Until this leaf the run logged it, set the value in `$`
// and then threw out of the call that applied it, so the part ran its old build under the new value. The run is the
// authority on what a param input does: it refuses one before it is logged (N017), the run unchanged, as it does a
// value outside the declaration (N008), and `run.refusal(entry)` says what an input would be refused for, with no
// effect, from the function the log uses.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, RunError, replay } from "../index.js";
import { run as runProgram, name, data } from "../../define/index.js";
import { workbench } from "../../workbench/index.js";
import { tiny, composedFrom } from "./helpers.js";

const PARAM = { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" };
const W = tiny("w", { state: { size: "f64", t: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { param: PARAM } }, {
  clock: () => ({ tick: 1 / 4 }),
  // a record of size 13 fails its init, so a rebuild to it keeps the record and the params in force
  init: (r) => { if (r.size === 13) throw new Error("size 13 does not start"); return { size: r.size ?? -1, t: 0 }; },
  step: (s, ctx) => ({ size: s.size, t: s.t + ctx.dt * ctx.params.speed }),
});
const g = W.grammar;
/** `n` is read at build time (the size is twice it); `speed` at run time. */
const program = ($) => g("box").param("n", { value: 3, min: 1, max: 9 }).param("speed", { value: 1, min: 0, max: 4 }).size($.n * 2);
const record0 = () => runProgram(program).record;
const comp = (record = record0()) => {
  const c = composedFrom(workbench("c").part(g("box").param("speed", { value: 1, min: 0, max: 4 }).size(6)).show("state"));
  return { ...c, parts: [{ ...c.parts[0], record }] };
};
/** A build that refuses n = 7, and one that gives no record for n = 8; `calls` counts them. */
function builder() {
  const b = (_part, values) => {
    b.calls.push({ ...values });
    if (values.n === 7) throw new Error("n may not be 7");
    if (values.n === 8) return null;
    return runProgram(program, { values }).record;
  };
  b.calls = [];
  return b;
}
const opts = { runtimes: [W.runtime], checkpointEvery: 0.25 };
const isRefusal = (code) => (e) => e instanceof RunError && e.diagnostics.length === 1 && e.diagnostics[0].code === code;
/** Everything of a run a refused input, or a question, must leave as it was. */
const whole = (run) => JSON.stringify({ record: run.record(), params: run.params("box"), state: run.state("box"), key: run.key("box"), revision: run.revision, diagnostics: run.diagnostics, jumps: run.jumps, next: run.nextInstant(), composed: run.composed.parts[0].record });
const param = (n, value) => ({ kind: "param", part: "box", name: n, value });

test("a build-time param input whose rebuild throws is refused before it is logged: N017, and the run is unchanged", () => {
  for (const send of ["input", "inputNow"]) {
    const build = builder();
    const live = createRun(comp(), { ...opts, build });
    live.runUntil(0.5);
    const before = whole(live);
    assert.throws(() => live[send](param("n", 7)), (x) => isRefusal("N017")(x) && /box\.\$\.n is read at build time/.test(x.message) && /n may not be 7/.test(x.message) && /not logged and the run is unchanged/.test(x.message), send);
    assert.equal(whole(live), before, `${send}: the log, the hashes, the build events, the params and the state are as they were`);
    // a build that gives no record is refused the same way
    assert.throws(() => live[send](param("n", 8)), (x) => isRefusal("N017")(x) && /gave no record/.test(x.message), send);
    assert.equal(whole(live), before, send);
    assert.doesNotThrow(() => live.runUntil(1), "nothing is left in the log to throw later");
    assert.equal(live.params("box").n, 3);
    // what must still work: a value that builds
    live[send](param("n", 5));
    live.runUntil(1.5);
    assert.deepEqual(live.params("box"), { n: 5, speed: 1 });
    assert.equal(live.state("box").size, 10);
    assert.equal(live.builds.length, 1);
    assert.equal(live.builds[0].ok, true);
    assert.equal(replay(comp(), { ...opts, build: builder() }, live.record()).ok, true, `${send}: the log replays`);
  }
});

test("a build-time param input that builds calls the host's build once: the record it was judged by is the one applied", () => {
  const build = builder();
  const live = createRun(comp(), { ...opts, build });
  live.runUntil(0.5);
  live.inputNow(param("n", 5));
  assert.deepEqual(build.calls, [{ n: 5, speed: 1 }]);
  assert.equal(live.state("box").size, 10);
  // and a rewind applies it again by building it again, not from what was kept
  live.runUntil(1);
  live.rewind(0.6);
  assert.equal(build.calls.length, 2);
  assert.equal(live.state("box").size, 10);
});

test("a handed log whose first input to a part is a build-time edit that does not build is refused at createRun: N017", () => {
  assert.throws(() => createRun(comp(), { ...opts, build: builder(), inputs: [{ ...param("n", 7), T: 1 }] }), isRefusal("N017"));
  // what must still work: the same log with a value that builds
  const run = createRun(comp(), { ...opts, build: builder(), inputs: [{ ...param("n", 4), T: 1 }] });
  run.runUntil(1.5);
  assert.equal(run.state("box").size, 8);
});

test("a build-time edit that cannot be judged when it is logged, and does not build as it applies, is not applied: N017 noted, the part keeps its build and its params, and nothing throws", () => {
  const build = builder();
  const live = createRun(comp(), { ...opts, build });
  live.runUntil(0.5);
  // behind a rebuild of the part not yet applied, the record it applies under is not the one in force now
  live.input({ kind: "rebuild", part: "box", record: record0() });
  live.input(param("n", 7));
  assert.equal(live.log.inputs.length, 2, "logged: what it will build under is not known yet");
  assert.doesNotThrow(() => live.runUntil(1.5));
  assert.deepEqual(live.params("box"), { n: 3, speed: 1 }, "never set under a build it does not have");
  assert.equal(live.state("box").size, 6);
  assert.deepEqual(live.diagnostics.map((d) => [d.code, d.part, d.T]), [["N017", "box", "3/4"]]);
  assert.match(live.diagnostics[0].message, /n may not be 7.*not applied; box keeps its build/);
  // the same in a replay, a restart from the log, and a rewind across it
  assert.equal(replay(comp(), { ...opts, build: builder() }, live.record()).ok, true);
  const again = createRun(comp(), { ...opts, build: builder(), inputs: live.log.inputs });
  again.runUntil(1.5);
  assert.deepEqual(again.params("box"), { n: 3, speed: 1 });
  assert.deepEqual(again.hashes, live.hashes);
  const hashes = JSON.stringify(live.hashes);
  live.rewind(0.6);
  live.runUntil(1.5);
  assert.equal(JSON.stringify(live.hashes), hashes);
  assert.deepEqual(live.params("box"), { n: 3, speed: 1 });
});

test("run.refusal says what an input would be refused for, with no effect, and agrees with the call on every input", () => {
  const cases = [
    [param("n", 5), null], [param("n", 7), "N017"], [param("n", 8), "N017"], [param("n", 50), "N008"], [param("n", "x"), "N008"],
    [param("speed", 2), null], [param("speed", 9), "N008"], [param("other", 2), null],
    [{ kind: "param", part: "nope", name: "n", value: 5 }, "N009"],
    [{ kind: "control", part: "box", name: "pad", value: {} }, "N011"],
    [{ kind: "rebuild", part: "box", record: record0() }, null],
  ];
  for (const [entry, code] of cases) {
    const live = createRun(comp(), { ...opts, build: builder() });
    live.runUntil(0.5);
    const before = whole(live);
    const said = live.refusal(entry);
    assert.equal(whole(live), before, `${JSON.stringify(entry)}: asking changes nothing`);
    assert.equal(said === null ? null : said.diagnostics[0].code, code, JSON.stringify(entry));
    if (said) assert.ok(said instanceof RunError);
    // the call gives the same answer, for inputNow (no T) and for input at a stamp
    let thrown = null;
    try { live.inputNow(entry); } catch (e) { thrown = e; }
    assert.equal(thrown === null ? null : thrown.diagnostics[0].code, code, `inputNow ${JSON.stringify(entry)}`);
    assert.equal(thrown?.message ?? null, said?.message ?? null, "the same words");
    const later = createRun(comp(), { ...opts, build: builder() });
    later.runUntil(0.5);
    const at = later.refusal({ ...entry, T: 0.75 });
    let thrownAt = null;
    try { later.input({ ...entry, T: 0.75 }); } catch (e) { thrownAt = e; }
    assert.equal(thrownAt?.message ?? null, at?.message ?? null, `input at a stamp ${JSON.stringify(entry)}`);
  }
  // with no build, a build-time edit is N010 both ways, and a run-time one is taken
  const bare = createRun(comp(), opts);
  bare.runUntil(0.5);
  const before = whole(bare);
  assert.equal(bare.refusal(param("n", 5))?.diagnostics[0].code, "N010");
  assert.equal(bare.refusal(param("speed", 2)), null);
  assert.equal(whole(bare), before);
  assert.throws(() => bare.inputNow(param("n", 5)), isRefusal("N010"));
  // a stamp the call would not take throws here as it does there, and is no RunError
  assert.throws(() => bare.refusal({ ...param("speed", 2), T: 0.25 }), (e) => !(e instanceof RunError) && /not after the last instant run/.test(e.message));
});

test("run.refusal judges an input behind what is logged before it as the log would: unknowable, so not refused", () => {
  const live = createRun(comp(), { ...opts, build: builder() });
  live.runUntil(0.5);
  live.input({ kind: "rebuild", part: "box", record: record0(), T: 0.75 });
  assert.equal(live.refusal({ ...param("n", 7), T: 0.75 }), null);
  assert.doesNotThrow(() => live.input({ ...param("n", 7), T: 0.75 }));
});

test("run.refusal asks the host's build once per value while nothing is logged: a judge that asks at every frame costs a build per value, not per question", () => {
  const build = builder();
  const live = createRun(comp(), { ...opts, build, frames: "display" });
  live.runUntil(0.5);
  for (let frame = 0; frame < 4; frame++) {
    for (const n of [4, 5, 7]) assert.equal(live.refusal(param("n", n))?.diagnostics[0].code ?? null, n === 7 ? "N017" : null);
    // a display frame is no input to a part: what was learned stands
    live.input({ kind: "frame", T: 0.5 + (frame + 1) / 60 });
    live.advance(0.5 + (frame + 1) / 60);
  }
  assert.deepEqual(build.calls.map((c) => c.n), [4, 5, 7]);
  // an input logged in between (a host puts a new text in force by one, and may have changed what its build does) asks again
  live.inputNow(param("speed", 2));
  assert.equal(live.refusal(param("n", 5)), null);
  assert.deepEqual(build.calls.at(-1), { n: 5, speed: 2 });
  assert.equal(build.calls.length, 4);
  // the call itself always builds: what it applies is never what a question learned
  live.inputNow(param("n", 5));
  assert.equal(build.calls.length, 5);
  assert.equal(live.state("box").size, 10);
  // and a refused call does not stand in for a question's answer after it
  assert.equal(live.refusal(param("n", 7))?.diagnostics[0].code, "N017");
  assert.throws(() => live.inputNow(param("n", 7)), isRefusal("N017"));
});

test("what run.refusal learned does not outlive a logged input, even one that leaves the part's params and record standing (a new text whose rebuild failed)", () => {
  // a host puts a new text in force by a rebuild input, and its build is the new text's from then on, whether or not the rebuild took
  let strict = false;
  const build = (_part, values) => { if (strict && values.n === 5) throw new Error("the new text refuses 5"); return runProgram(program, { values }).record; };
  const live = createRun(comp(), { ...opts, build });
  live.runUntil(0.5);
  assert.equal(live.refusal(param("n", 5)), null);
  strict = true;
  live.inputNow({ kind: "rebuild", part: "box", record: runProgram(() => g("box").param("n", { value: 3, min: 1, max: 9 }).param("speed", { value: 1, min: 0, max: 4 }).size(13)).record });
  assert.equal(live.builds.at(-1).ok, false, "the rebuild failed: the record and the params in force are the ones the answer was learned under");
  assert.equal(live.refusal(param("n", 5))?.diagnostics[0].code, "N017", "asked again of the host's build as it is now");
  assert.throws(() => live.inputNow(param("n", 5)), isRefusal("N017"), "as the call answers");
});
