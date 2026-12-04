// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// The timeline follows the clock source (Ben, 2026-12-04; project/2026-12-02-timeline-holds-the-program-design.md,
// "Narrowed 2026-12-04"): a run with clock "none" keeps no checkpoints for rewind beyond the one at the start, a run on
// a display clock keeps them as before, and the input log, replay and the state hashes hold for both. On a lens-less
// pair of small Dialects of kit/run's tests (a counter that reads its param and an event): no founding example.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, replay } from "../index.js";
import { workbench } from "../../workbench/index.js";
import { qText } from "../../define/rational.js";
import { tiny, ticker, composedFrom } from "./helpers.js";

/** A counter that adds its param v each step and sums the events it gets; on a display clock it sits beside a ticker. */
function scene(none) {
  const P = tiny("p", { state: { k: "f64", got: "f64" }, inputs: false, ports: { out: {}, in: { e: { seam: "Event<{ n: f64 }>" } } } },
    { clock: () => ({ demand: true }), init: () => ({ k: 0, got: 0 }), step: (s, c) => ({ k: s.k + c.params.v, got: s.got * 3 + c.inputs.e.reduce((a, r) => a + r.n, 0) }), events: { in: { e: 64 } } });
  const tk = ticker("tk", { tick: 1 / 4 });
  let w = workbench("c").part(P.grammar("p").param("v", { value: 1 }));
  if (none) w = w.clock("none"); else w = w.part(tk.part);
  return { composed: composedFrom(w.show("state")), options: { runtimes: none ? [P.runtime] : [P.runtime, tk.runtime] } };
}
const param = (value) => ({ kind: "param", part: "p", name: "v", value });
const inp = (n) => ({ kind: "in", part: "p", name: "e", value: { n } });

/** A run given ten inputs, and run on to 3 s (the display one, whose ticker steps it, takes a checkpoint a second). */
function played(none) {
  const { composed, options } = scene(none);
  const run = createRun(composed, options);
  for (let i = 1; i <= 10; i++) { run.inputNow(i % 2 ? inp(i) : param(i)); if (!none) run.runUntil(i / 3); }
  return { composed, options, run };
}

test("clock none: the run keeps no checkpoint after the one at its start, however many inputs it takes", () => {
  const { run } = played(true);
  assert.equal(run.clock, "none");
  assert.ok(run.hashes.length > 5, "it did step at each input");
  assert.equal(run.checkpoints.length, 1, "only the start, which a rewind to the beginning (and a replay's oracle) restores");
});

test("a display clock keeps its checkpoints: one per interval of its time", () => {
  const { run } = played(false);
  assert.equal(run.clock, "display");
  assert.ok(run.checkpoints.length >= 3, `${run.checkpoints.length} checkpoints`);
});

test("clock none: the input log replays to the same state hash at every instant", () => {
  const { composed, options, run } = played(true);
  const r = replay(composed, options, JSON.parse(JSON.stringify(run.record())));
  assert.equal(r.ok, true, JSON.stringify(r.diagnostics));
  assert.deepEqual(r.run.hashes, run.hashes);
});

test("clock none: the fork that judges an input and a rewind to a past input still work with no checkpoint taken", () => {
  const { composed, options, run } = played(true);
  const reached = qText(run.T);
  const was = JSON.stringify(run.hashes);
  // a refused input is judged on a fork, which restores the run exactly
  assert.throws(() => run.inputNow({ kind: "param", part: "p", name: "v", value: "not a number" }), /N008/);
  assert.equal(qText(run.T), reached);
  assert.equal(JSON.stringify(run.hashes), was, "the refusal left the run as it was");
  // rewind (the oracle's own way back, no scrubber) replays forward from the start and lands on the same state
  const at = run.hashes[4];
  run.rewind(Number(at.T.split("/")[0]) / Number(at.T.split("/")[1] ?? 1));
  assert.equal(run.hashes.at(-1).hash, at.hash);
  assert.equal(run.checkpoints.length, 1);
  void composed; void options;
});
