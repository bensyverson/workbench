// run.rebuildNow: an edit's rebuild inputs put in force all or none. One that would fail, or a throw on the way, leaves
// the run, its log and its later history as they were; when all take, the log is what inputNow one by one would leave.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, replay } from "../index.js";
import { workbench } from "../../workbench/index.js";
import { tiny, composedFrom } from "./helpers.js";

/** Two counters that tick every 1/4 s; a size of 13 throws in init. */
function counters() {
  const runtime = { clock: () => ({ tick: 1 / 4 }), init: (/** @type {any} */ r) => { if (r.size === 13) throw new Error("13 is unlucky"); return { k: r.size }; }, step: (/** @type {any} */ s) => ({ k: s.k + 1 }) };
  const P = tiny("prod", { state: { k: "f64" }, ports: { out: { v: { seam: "f64", from: "k" } } } }, runtime);
  const C = tiny("cons", { state: { v: "f64" }, ports: { in: { v: { seam: "f64", default: 0 } } } },
    { clock: () => ({ tick: 1 / 4 }), init: () => ({ v: 0 }), step: (/** @type {any} */ _s, /** @type {any} */ c) => ({ v: c.inputs.v }) });
  const a = /** @type {any} */ (P.grammar("a").size(1)), b = /** @type {any} */ (C.grammar("b"));
  const composed = composedFrom(workbench("f").part(a).part(b).wire(a.out.v, b.in.v).show("state"));
  /** @param {number} n */
  const sized = (n) => ({ kind: "rebuild", part: "a", record: /** @type {any} */ (P.grammar("a").size(n)).build() });
  const made = () => createRun(composed, { runtimes: [P.runtime, C.runtime] });
  return { composed, runtimes: [P.runtime, C.runtime], made, sized };
}

/** What an edit that is not taken must not touch. @param {any} run */
const stands = (run) => ({ record: run.record(), builds: [...run.builds], diagnostics: [...run.diagnostics], state: run.state("a"), key: run.key("a"), revision: run.revision, jumps: run.jumps, later: run.later, T: run.T, next: run.nextInstant() });

test("a rebuild that would fail is said, naming the part, and changes nothing of the run", () => {
  const { composed, runtimes, made, sized } = counters();
  const run = made();
  run.runUntil(1);
  const was = stands(run);
  const [problem, ...more] = run.rebuildNow([sized(13)]);
  assert.deepEqual([problem.part, problem.code, more.length], ["a", "N004", 0]);
  assert.match(problem.message ?? "", /13 is unlucky/);
  assert.deepEqual(stands(run), was);
  run.runUntil(2);
  assert.equal(replay(composed, { runtimes }, run.record()).ok, true);
});

test("one that fails takes back those before it, and every one that would fail is said", () => {
  const { made, sized } = counters();
  const run = made();
  run.runUntil(1);
  const was = stands(run);
  assert.equal(run.rebuildNow([sized(13), sized(2), sized(13)]).length, 2);
  assert.equal(run.rebuildNow([sized(2), sized(13)]).length, 1);
  assert.deepEqual(stands(run), was);
});

test("rebuilds that all take are in force, logged as inputNow logs them", () => {
  const { composed, runtimes, made, sized } = counters();
  const run = made(), one = made();
  for (const r of [run, one]) r.runUntil(1);
  assert.deepEqual(run.rebuildNow([sized(2), sized(5)]), []);
  one.inputNow(sized(2));
  one.inputNow(sized(5));
  for (const r of [run, one]) r.runUntil(2);
  assert.deepEqual(run.record(), one.record());
  assert.equal(replay(composed, { runtimes }, run.record()).ok, true);
});

test("a later history a rewind kept is dropped by an edit that takes, and stays when it does not", () => {
  const { composed, runtimes, made, sized } = counters();
  const run = made();
  run.runUntil(2);
  run.rewind(1, { keepLater: true });
  const was = stands(run);
  assert.equal(run.rebuildNow([sized(2), sized(13)]).length, 1);
  assert.deepEqual(stands(run), was);
  run.runUntil(2);
  assert.equal(replay(composed, { runtimes }, run.record()).ok, true);
  run.rewind(1, { keepLater: true });
  assert.deepEqual(run.rebuildNow([sized(2)]), []);
  assert.equal(run.later, null);
});

test("a throw part way takes back what was in", () => {
  const { made, sized } = counters();
  const run = made();
  run.runUntil(1);
  const was = stands(run);
  assert.throws(() => run.rebuildNow([sized(2), { ...sized(5), part: "nobody" }]), /nobody/);
  assert.deepEqual(stands(run), was);
});
