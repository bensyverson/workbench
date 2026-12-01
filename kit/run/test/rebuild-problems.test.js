// run.rebuildProblems: why rebuilds put in force at once would fail, asked with no effect, so a host can refuse an edit
// before anything is logged.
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
  return { composed, runtimes: [P.runtime, C.runtime], sized };
}

/** What a question must not touch. @param {any} run */
const stands = (run) => ({ record: run.record(), builds: [...run.builds], diagnostics: [...run.diagnostics], state: run.state("a"), key: run.key("a"), revision: run.revision, jumps: run.jumps });

test("it says why a rebuild would fail, naming the part, and changes nothing of the run", () => {
  const { composed, runtimes, sized } = counters();
  const run = createRun(composed, { runtimes });
  run.runUntil(1);
  const was = stands(run);
  const [problem, ...more] = run.rebuildProblems([sized(13)]);
  assert.deepEqual([problem.part, problem.code, more.length], ["a", "N004", 0]);
  assert.match(problem.message, /13 is unlucky/);
  assert.deepEqual(stands(run), was);
  run.runUntil(2);
  assert.equal(replay(composed, { runtimes }, run.record()).ok, true);
});

test("rebuilds that all take give no problem, and nothing is put in force", () => {
  const { composed, runtimes, sized } = counters();
  const run = createRun(composed, { runtimes });
  run.runUntil(1);
  const was = stands(run);
  assert.deepEqual(run.rebuildProblems([sized(2), sized(5)]), []);
  assert.deepEqual(run.rebuildProblems([]), []);
  assert.deepEqual(stands(run), was);
});

test("every one that would fail is said, each tried after the ones before it", () => {
  const { composed, runtimes, sized } = counters();
  const run = createRun(composed, { runtimes });
  assert.equal(run.rebuildProblems([sized(13), sized(2), sized(13)]).length, 2);
  assert.deepEqual(run.builds, []);
});
