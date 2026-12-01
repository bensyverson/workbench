// @ts-nocheck: red probes of the second review of 1621712 and 1f2a8ef, todo until their findings are fixed.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun } from "../../run/index.js";
import { workbench } from "../../workbench/index.js";
import { tiny, composedFrom } from "../../run/test/helpers.js";
import { MOVED, bench, fused } from "./core-fixture.js";

/** Two parts whose frame edges agree only while a's size times b's is 1. */
function paired() {
  const runtime = { clock: () => ({ tick: 1 / 4 }), init: () => ({ n: 0 }), step: (s) => ({ n: s.n + 1 }) };
  const dialect = (name, from, to) => tiny(name, {
    state: { n: "f64" }, inputs: false, ports: {},
    frames: { [from]: { dims: 2, note: from }, [to]: { dims: 2, note: to } },
    edges: (r) => [{ from, to, scale: r.size, offset: 0 }],
  }, runtime);
  const A = dialect("pa", "cell", "px"), B = dialect("pb", "q", "r");
  const part = (D, n, size) => D.grammar(n).size(size);
  const composed = (x, y) => {
    const a = part(A, "a", x), b = part(B, "b", y);
    return composedFrom(workbench("paired").part(a).part(b).edge(a.frame.px, b.frame.q, { scale: 1 }).edge(a.frame.cell, b.frame.r, { scale: 1 }).show("state"));
  };
  const rebuild = (D, n, size) => ({ kind: "rebuild", part: n, record: part(D, n, size).build() });
  return { composed, runtimes: [A.runtime, B.runtime], A, B, rebuild };
}

test("an edit that changes two parts together is taken in place when the new text runs by itself", { todo: "L2Se5t" }, () => {
  const p = paired();
  createRun(p.composed(2, 0.5), { runtimes: p.runtimes }).runUntil(1);
  const run = createRun(p.composed(1, 1), { runtimes: p.runtimes });
  run.runUntil(1);
  assert.deepEqual(run.rebuildNow([p.rebuild(p.A, "a", 2), p.rebuild(p.B, "b", 0.5)]), []);
});

test("undo reaches the text the workbench was opened with, a part of which cannot start", { todo: "08wTMv" }, async (t) => {
  const b = bench();
  b.core.add(await fused());
  t.after(() => { delete globalThis.roverFuse; });
  globalThis.roverFuse = 20;
  await b.core.open();
  assert.equal((await b.core.apply(MOVED)).ok, true);
  const r = await b.core.undo();
  assert.equal(r.ok, true, JSON.stringify(r));
});
