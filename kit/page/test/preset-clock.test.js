// @ts-nocheck: the fixture Grammar is built at run time, so its builder chains are untyped.
// A package played alone has no .clock call to read, so the clock is decided where the runtime is known: a preset whose
// every part's runtime clock is { demand: true } plays as clock "none" (no scrubber, only the start checkpoint), and a
// preset with a tick or frame part keeps the display clock. A workbench file's own .clock (or none) is never overridden.
// Fixtures: a thermostat and a counter of kit/run's helpers, which are no game and no founding example.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun } from "../../run/index.js";
import { workbench } from "../../workbench/index.js";
import { tiny, composedFrom } from "../../run/test/helpers.js";
import { examplePreset } from "../index.js";

/** A small package whose runtime clock is `clock`. */
function pkg(clock) {
  return tiny("thermo", { state: { k: "f64" }, inputs: false, ports: { in: {}, out: {} } },
    { clock: () => clock, init: () => ({ k: 0 }), step: (s) => ({ k: s.k + 1 }) });
}
const alone = (W) => examplePreset("thermo", () => W.grammar("t"));

test("a preset whose only part is demand-only plays as clock none: the record, the run and the timeline say so", () => {
  const W = pkg({ demand: true });
  const p = alone(W);
  assert.deepEqual(p.diagnostics, []);
  assert.equal(p.composed.clock, "none");
  const run = createRun(p.composed, { runtimes: [W.runtime], build: p.build });
  assert.equal(run.clock, "none");
  assert.equal(run.timeline, false);
  run.runUntil(2);
  assert.equal(run.checkpoints.length, 1, "only the start checkpoint");
});

test("a preset with a tick part keeps the display clock and its checkpoints", () => {
  const W = pkg({ tick: 1 / 4 });
  const p = alone(W);
  assert.equal(p.composed.clock, "display");
  const run = createRun(p.composed, { runtimes: [W.runtime], build: p.build });
  assert.equal(run.timeline, true);
  run.runUntil(3);
  assert.ok(run.checkpoints.length >= 3);
});

test("a preset with a frame part keeps the display clock", () => {
  const W = pkg({ frame: true });
  assert.equal(alone(W).composed.clock, "display");
});

test("a workbench file of one demand part with no .clock call keeps its display default, and its own .clock is read as written", () => {
  const W = pkg({ demand: true });
  assert.equal(composedFrom(workbench("w").part(W.grammar("t")).show("state")).clock, "display");
  assert.equal(composedFrom(workbench("w").part(W.grammar("t")).clock("none").show("state")).clock, "none");
  assert.equal(composedFrom(workbench("w").part(pkg({ tick: 1 / 4 }).grammar("t")).clock("display").show("state")).clock, "display");
});
