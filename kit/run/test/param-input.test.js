// @ts-nocheck: the fixture Grammar is built at run time, so its builder chains are untyped.
// A part's params as the run holds them (run.params, review H1: the page host kept its own map, which outlived a
// rewind), and a param input checked when it is logged (review H2: one past its range or of the wrong type was
// applied unchecked, so a build-time param threw inside the rebuild and a run-time one ran silently).
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, RunError, replay } from "../index.js";
import { run as runProgram, name, data } from "../../define/index.js";
import { workbench } from "../../workbench/index.js";
import { tiny, composedFrom } from "./helpers.js";

const PARAM = { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" };
const W = tiny("w", { state: { size: "f64", t: "f64" }, inputs: false, ports: { out: {}, in: {} }, slots: { param: PARAM } }, {
  clock: () => ({ tick: 1 / 4 }),
  init: (r) => ({ size: r.size ?? -1, t: 0 }),
  step: (s, ctx) => ({ size: s.size, t: s.t + ctx.dt * ctx.params.speed }),
});
const g = W.grammar;
/** Reads `n` at build time (the size), `speed` only at run time. */
const program = ($) => g("box").param("n", { value: 3, min: 1, max: 9 }).param("speed", { value: 1, min: 0, max: 4 }).size($.n * 2);
const build = (_part, values) => runProgram(program, { values }).record;

function start(options = {}) {
  const { record } = runProgram(program);
  const composed = composedFrom(workbench("c").part(g("box").param("n", { value: 3, min: 1, max: 9 }).param("speed", { value: 1, min: 0, max: 4 }).size(6)).show("state"));
  return createRun({ ...composed, parts: [{ ...composed.parts[0], record }] }, { runtimes: [W.runtime], build, checkpointEvery: 0.25, ...options });
}

test("run.params(part) is the part's params now, frozen: the declared values, then each input applied", () => {
  const run = start();
  assert.deepEqual(run.params("box"), { n: 3, speed: 1 });
  assert.ok(Object.isFrozen(run.params("box")));
  run.runUntil(0.5);
  run.input({ kind: "param", part: "box", name: "speed", value: 2 });
  assert.deepEqual(run.params("box"), { n: 3, speed: 1 }, "stamped at the next instant, so not applied yet");
  run.runUntil(0.75);
  assert.deepEqual(run.params("box"), { n: 3, speed: 2 });
  run.input({ kind: "param", part: "box", name: "n", value: 5 });
  run.runUntil(1);
  assert.deepEqual(run.params("box"), { n: 5, speed: 2 });
  assert.equal(run.state("box").size, 10);
  assert.throws(() => run.params("nope"), /no part 'nope'/);
});

test("run.params(part) after a rewind to before an edit is the params as they stood then", () => {
  const run = start();
  run.runUntil(1);
  run.input({ kind: "param", part: "box", name: "speed", value: 3 });
  run.input({ kind: "param", part: "box", name: "n", value: 7 });
  run.runUntil(2);
  assert.deepEqual(run.params("box"), { n: 7, speed: 3 });
  run.rewind(0.5);
  assert.deepEqual(run.params("box"), { n: 3, speed: 1 });
  run.runUntil(3);
  assert.deepEqual(run.params("box"), { n: 3, speed: 1 }, "a rewind is a branch: the edits are gone");
});

test("run.params(part) after a rebuild input takes the new record's declared value for a param nothing set", () => {
  const run = start();
  run.runUntil(0.5);
  run.input({ kind: "param", part: "box", name: "speed", value: 2 });
  const next = runProgram(($) => g("box").param("n", { value: 4, min: 1, max: 9 }).param("speed", { value: 1, min: 0, max: 4 }).size($.n * 2)).record;
  run.input({ kind: "rebuild", part: "box", record: next });
  run.runUntil(1);
  assert.deepEqual(run.params("box"), { n: 4, speed: 2 });
});

/** A rebuild input whose record is an edited text's, which alone drops set values. */
const edited = (record) => ({ kind: "rebuild", part: "box", record, text: "edited" });

test("an edited text's record that no longer declares a param drops its value; a value of an undeclared name is kept", () => {
  const run = start();
  run.runUntil(0.5);
  run.input({ kind: "param", part: "box", name: "n", value: 5 });
  run.input({ kind: "param", part: "box", name: "speed", value: 2 });
  run.input({ kind: "param", part: "box", name: "extra", value: 7 });
  const without = runProgram(($) => g("box").param("speed", { value: 1, min: 0, max: 4 }).size(6)).record;
  run.input(edited(without));
  run.runUntil(1);
  assert.deepEqual(run.params("box"), { speed: 2, extra: 7 });
  // a later rebuild brings nothing of it back
  run.input(edited(runProgram(($) => g("box").param("speed", { value: 1, min: 0, max: 4 }).size(8)).record));
  run.runUntil(1.5);
  assert.deepEqual(run.params("box"), { speed: 2, extra: 7 });
  assert.ok(!("n" in run.params("box")));
  // declared again, it is the declared value
  run.input(edited(runProgram(program).record));
  run.runUntil(2);
  assert.deepEqual(run.params("box"), { n: 3, speed: 2, extra: 7 });
});

test("an edited text's declaration that no longer takes a set value drops it to the declared one; one it takes is kept", () => {
  const run = start();
  run.runUntil(0.5);
  run.input({ kind: "param", part: "box", name: "speed", value: 3 });
  const speed = (max) => runProgram(($) => g("box").param("n", { value: 3, min: 1, max: 9 }).param("speed", { value: 1, min: 0, max }).size($.n * 2)).record;
  const rebuild = (max, until) => { run.input(edited(speed(max))); run.runUntil(until); return run.params("box").speed; };
  assert.equal(rebuild(3, 1), 3);
  assert.equal(rebuild(2, 1.5), 1);
  assert.equal(rebuild(4, 2), 1, "a dropped value does not come back");
});

test("a set value whose option or type an edited text's declaration no longer takes is dropped to the declared one", () => {
  const run = start();
  const record = runProgram(program).record;
  // the fixture's params are numbers: these declarations are written into the record by hand
  const mode = (decl) => ({ ...record, params: { ...record.params, mode: decl } });
  const rebuild = (decl, until) => { run.input(edited(mode(decl))); run.runUntil(until); return run.params("box").mode; };
  rebuild({ value: "a", options: ["a", "b", "c"] }, 0.5);
  run.input({ kind: "param", part: "box", name: "mode", value: "c" });
  assert.equal(rebuild({ value: "a", options: ["a", "c"] }, 1), "c");
  assert.equal(rebuild({ value: "a", options: ["a", "b"] }, 1.5), "a");
  run.input({ kind: "param", part: "box", name: "mode", value: "b" });
  assert.equal(rebuild({ value: true }, 2), true);
});

/** `speed` declared as given, or no param at all. */
const declaring = (speed) => runProgram(($) => (speed ? g("box").param("speed", speed) : g("box")).size(6)).record;

test("a dropped value's name is no longer set: the param follows a later record's declared value", () => {
  const run = start();
  const composed = run.composed;
  run.runUntil(0.5);
  run.input({ kind: "param", part: "box", name: "speed", value: 3 });
  run.runUntil(0.75);
  const rebuild = (value, until) => { run.input(edited(declaring({ value, min: 0, max: 2 }))); run.runUntil(until); return run.params("box").speed; };
  assert.equal(rebuild(1, 1), 1);
  assert.equal(rebuild(2, 1.5), 2);
  const record = run.record();
  assert.deepEqual(replay(composed, { runtimes: [W.runtime], build }, record).diagnostics, []);
  // a rewind to before the drop has the value set again, and a rebuild from there drops it again
  run.rewind(0.75);
  assert.equal(run.params("box").speed, 3);
  assert.equal(rebuild(1, 1), 1);
  assert.equal(rebuild(2, 1.5), 2);
});

test("an edited text's rebuild that fails drops nothing", () => {
  const run = start();
  run.runUntil(0.5);
  run.input({ kind: "param", part: "box", name: "speed", value: 3 });
  run.input(edited({ ...declaring({ value: 1, min: 0, max: 2 }), size: "no number" }));
  run.runUntil(1);
  assert.ok(run.builds.at(-1).diagnostics.length > 0);
  assert.equal(run.params("box").speed, 3);
  run.input({ kind: "rebuild", part: "box", record: declaring({ value: 1, min: 0, max: 4 }) });
  run.runUntil(1.5);
  assert.equal(run.params("box").speed, 3);
});

test("a rebuild that puts no edited text in force keeps set values, whatever its record declares", () => {
  const run = start();
  run.runUntil(0.5);
  run.input({ kind: "param", part: "box", name: "speed", value: 3 });
  const rebuild = (decl, until) => { run.input({ kind: "rebuild", part: "box", record: declaring(decl) }); run.runUntil(until); return run.params("box").speed; };
  assert.equal(rebuild({ value: 1, min: 0, max: 2 }, 1), 3);
  assert.equal(rebuild(null, 1.5), 3);
  assert.equal(rebuild({ value: 1, min: 0, max: 4 }, 2), 3);
});

test("a rebuild input whose text is not EDITED_TEXT is refused, logged live or read back; without one it is taken", () => {
  const run = start();
  const composed = run.composed;
  run.runUntil(0.5);
  run.input({ kind: "param", part: "box", name: "speed", value: 3 });
  run.runUntil(0.75);
  const record = declaring({ value: 1, min: 0, max: 2 });
  for (const text of ["Edited", true, null, ""]) {
    for (const log of [() => run.input({ kind: "rebuild", part: "box", record, text }), () => run.inputNow({ kind: "rebuild", part: "box", record, text })]) {
      assert.throws(log, /text is "edited" or left out/, JSON.stringify(text));
    }
  }
  assert.equal(run.log.inputs.length, 1);
  assert.equal(run.params("box").speed, 3);
  run.input(edited(record));
  run.runUntil(1);
  const read = JSON.parse(JSON.stringify(run.record()));
  assert.deepEqual(replay(composed, { runtimes: [W.runtime], build }, read).diagnostics, []);
  read.log.inputs.at(-1).text = "edit";
  assert.throws(() => replay(composed, { runtimes: [W.runtime], build }, read), /text is "edited" or left out/);
  run.input({ kind: "rebuild", part: "box", record, text: undefined });
});

/** The parts of a run a refused input must leave as they were. */
const shape = (run) => ({ inputs: run.log.inputs.length, params: run.params("box"), T: run.seconds, builds: run.builds.length, diagnostics: run.diagnostics.length });

test("a param input past its range, of the wrong type or not finite is refused when it is logged: N008, the run unchanged", () => {
  for (const [label, name, value] of [["run-time past max", "speed", 100], ["build-time past max", "n", 100], ["build-time below min", "n", 0], ["build-time as text", "n", "5"], ["run-time NaN", "speed", NaN], ["run-time bool", "speed", true]]) {
    const run = start();
    run.runUntil(0.5);
    const before = shape(run);
    assert.throws(() => run.input({ kind: "param", part: "box", name, value }), (e) => {
      assert.ok(e instanceof RunError, label);
      assert.deepEqual(e.diagnostics.map((d) => d.code), ["N008"], label);
      assert.match(e.diagnostics[0].message, new RegExp(`box\\.\\$\\.${name}`), label);
      assert.equal(e.diagnostics[0].part, "box", label);
      return true;
    });
    assert.deepEqual(shape(run), before, label);
    run.runUntil(1.5); // and it runs on as before
    assert.equal(run.state("box").size, 6, label);
  }
});

test("a param input inside its range is still applied, at its bounds too, and the run replays", () => {
  const run = start();
  run.runUntil(0.5);
  run.input({ kind: "param", part: "box", name: "speed", value: 4 });
  run.input({ kind: "param", part: "box", name: "n", value: 9 });
  run.runUntil(1);
  assert.deepEqual(run.params("box"), { n: 9, speed: 4 });
  assert.equal(run.state("box").size, 18);
  const { record } = runProgram(program);
  const composed = composedFrom(workbench("c").part(g("box").param("n", { value: 3, min: 1, max: 9 }).param("speed", { value: 1, min: 0, max: 4 }).size(6)).show("state"));
  const again = replay({ ...composed, parts: [{ ...composed.parts[0], record }] }, { runtimes: [W.runtime], build, checkpointEvery: 0.25 }, run.record());
  assert.equal(again.ok, true);
});

test("a log handed to createRun that holds a param input the declaration refuses is refused at the start (N008)", () => {
  assert.throws(() => start({ inputs: [{ kind: "param", T: 0.5, part: "box", name: "n", value: 100 }] }), (e) => e instanceof RunError && e.diagnostics[0].code === "N008");
});
