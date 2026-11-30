// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// What run.jumps counts (issue iIwALj, review of 599bf88): a jump only when a run-control call moves run.T. The
// driver reads any change of it as a jump and resets its frame cadence to run.T, and after a preview run.T stands one
// stamp (inputNow's 1 ms) past the frame, so counting a call that moved nothing would restart the 1 ms-a-frame drift.
// A no-op step, a runUntil or advance already reached, a refused advance and a rewind to the same T count nothing.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, createDriver, replay } from "../index.js";
import { workbench } from "../../workbench/index.js";
import { MIN_FRAME } from "../../workbench/index.js";
import { tiny, ticker, composedFrom } from "./helpers.js";

/** A frame part `fp` (param v) and optionally a 1/8 s ticker. @param {boolean} [tick] */
function scene(tick = false) {
  const fp = tiny("fp", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} } }, { clock: () => ({ frame: true }), init: () => ({ k: 0 }), step: (s) => ({ k: s.k + 1 }) });
  const tk = ticker("tk", { tick: 1 / 8 });
  const runtimes = tick ? [fp.runtime, tk.runtime] : [fp.runtime];
  let c = workbench("c").part(fp.grammar("fp").param("v", { value: 1 }));
  if (tick) c = c.part(tk.part);
  const composed = composedFrom(c.show("state"));
  const run = createRun(composed, { runtimes, frames: "display", dev: false });
  return { composed, runtimes, run, driver: createDriver(run) };
}

/** A run whose only part is on demand, so step() has no instant to run. */
function demandOnly() {
  const d = tiny("d", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} } }, { clock: () => ({ demand: true }), init: () => ({ k: 0 }), step: (s) => ({ k: s.k + 1 }) });
  const composed = composedFrom(workbench("c").part(d.grammar("d")).show("state"));
  return createRun(composed, { runtimes: [d.runtime], frames: "display", dev: false });
}

/** @param {any} run @param {number} i */
const preview = (run, i) => run.inputNow({ kind: "param", part: "fp", name: "v", value: 1 + (i % 5) });

test("run.jumps grows only when run.T moves: a no-op step, runUntil, advance or refused advance counts nothing", () => {
  const d = demandOnly();
  assert.equal(d.step()?.T, "0", "the one instant a run of demand parts makes at 0, which moves nothing");
  const j0 = d.jumps;
  const t0 = d.seconds;
  assert.equal(d.step(), null, "no instant is due");
  assert.equal(d.jumps, j0, "a step that ran nothing is no jump");
  assert.equal(d.seconds, t0);

  const { run } = scene();
  run.runUntil(0.5);
  const j1 = run.jumps;
  run.runUntil(run.seconds);
  assert.equal(run.jumps, j1, "runUntil to the place already reached");
  assert.equal(run.seconds, 0.5);
  run.advance(run.seconds);
  assert.equal(run.jumps, j1, "advance to the place already reached");
  assert.equal(run.seconds, 0.5);
  assert.throws(() => run.advance(-1), /at least 0/);
  assert.equal(run.jumps, j1, "a refused advance leaves the run unchanged, so it is no jump");
  assert.equal(run.seconds, 0.5);

  run.advance(0.75);
  assert.equal(run.jumps, j1 + 1, "a real move counts");
  run.rewind(0.25);
  assert.equal(run.jumps, j1 + 2, "a rewind to another place counts");
  assert.equal(run.seconds, 0.25);
});

test("a no-op seek between a preview and its frame keeps the 60 Hz cadence", () => {
  const a = scene();
  for (let i = 0; i < 120; i++) { preview(a.run, i); a.run.runUntil(a.run.seconds); a.driver.frame(1 / 60); }
  assert.ok(Math.abs(a.run.seconds - 2) <= 0.001, `a no-op runUntil drove the display to ${a.run.seconds}`);
  const b = scene();
  for (let i = 0; i < 120; i++) { preview(b.run, i); try { b.run.advance(-1); } catch { /* refused: the run is unchanged */ } b.driver.frame(1 / 60); }
  assert.ok(Math.abs(b.run.seconds - 2) <= 0.001, `a refused advance drove the display to ${b.run.seconds}`);
});

test("a no-op seek between sub-MIN_FRAME frames keeps the merged wall time", () => {
  const wall = 0.001;
  assert.ok(wall < Number(MIN_FRAME.n) / Number(MIN_FRAME.d));
  const { run, driver } = scene();
  for (let i = 0; i < 120; i++) { preview(run, i); run.runUntil(run.seconds); driver.frame(wall); }
  assert.ok(run.seconds > 0.1, `the display stalled at ${run.seconds}`);
  const logged = run.log.inputs.filter((e) => e.kind === "frame").length;
  assert.ok(logged >= 20, `${logged} frames logged in 0.12 s of wall`);
});

test("a rewind to the same T drops an input logged ahead but counts no jump and leaves the cadence", () => {
  const { run, driver } = scene();
  for (let i = 0; i < 120; i++) driver.frame(1 / 60);
  assert.equal(run.seconds, 2);
  run.input({ kind: "param", part: "fp", name: "v", value: 2, T: 2.5 });
  assert.ok(run.log.inputs.some((e) => e.kind === "param"));
  const j = run.jumps;
  run.rewind(run.seconds);
  assert.equal(run.jumps, j, "the place did not move");
  assert.equal(run.seconds, 2);
  assert.ok(!run.log.inputs.some((e) => e.kind === "param"), "the input stamped after the target is dropped");
  preview(run, 0);
  driver.frame(1 / 60);
  assert.ok(Math.abs(run.seconds - (2 + 1 / 60)) <= 0.0015, String(run.seconds));
});

test("advance and run.step reset the driver's place as rewind and runUntil do", () => {
  const { run, driver } = scene();
  for (let i = 0; i < 120; i++) { preview(run, i); driver.frame(1 / 60); }
  const jumpAndFrame = (move) => {
    move();
    const at = run.seconds;
    preview(run, 0);
    driver.frame(1 / 60);
    return run.seconds - at;
  };
  assert.ok(Math.abs(jumpAndFrame(() => run.advance(3)) - 1 / 60) <= 0.0015, "advance");
  assert.ok(Math.abs(jumpAndFrame(() => run.runUntil(4)) - 1 / 60) <= 0.0015, "runUntil");
  // the run's own step: a ticker keeps an instant due, so this scene has one
  const t = scene(true);
  for (let i = 0; i < 10; i++) t.driver.frame(1 / 60);
  t.run.step();
  const at = t.run.seconds;
  preview(t.run, 0);
  t.driver.frame(1 / 60);
  assert.ok(Math.abs(t.run.seconds - at - 1 / 60) <= 0.0015, `step reset to ${at}: ${t.run.seconds}`);
});

test("a tick-only display run keeps its cadence across a preview each frame", () => {
  const tk = ticker("tk", { tick: 1 / 8 });
  const composed = composedFrom(workbench("c").part(tk.part.param("v", { value: 1 })).show("state"));
  const run = createRun(composed, { runtimes: [tk.runtime], frames: "display", dev: false });
  const driver = createDriver(run);
  for (let i = 0; i < 120; i++) {
    run.inputNow({ kind: "param", part: "tkx", name: "v", value: 1 });
    driver.frame(1 / 60);
  }
  assert.ok(Math.abs(run.seconds - 2) <= 0.001, String(run.seconds));
});

test("a demand-only display run keeps its cadence across a preview each frame", () => {
  const d = tiny("d", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} } }, { clock: () => ({ demand: true }), init: () => ({ k: 0 }), step: (s) => ({ k: s.k + 1 }) });
  const composed = composedFrom(workbench("c").part(d.grammar("d").param("v", { value: 1 })).show("state"));
  const run = createRun(composed, { runtimes: [d.runtime], frames: "display", dev: false });
  const driver = createDriver(run);
  for (let i = 0; i < 120; i++) {
    run.inputNow({ kind: "param", part: "d", name: "v", value: 1 + (i % 5) });
    driver.frame(1 / 60);
  }
  assert.ok(Math.abs(run.seconds - 2) <= 0.001, String(run.seconds));
});

test("a same-record rebuild preview each frame leaves the cadence", () => {
  const fp = tiny("fp", { state: { k: "f64" }, inputs: false, ports: { out: {}, in: {} } }, { clock: () => ({ frame: true }), init: () => ({ k: 0 }), step: (s) => ({ k: s.k + 1 }) });
  const composed = composedFrom(workbench("c").part(fp.grammar("fp").param("v", { value: 1 })).show("state"));
  const run = createRun(composed, { runtimes: [fp.runtime], frames: "display", dev: false });
  const driver = createDriver(run);
  const record = run.composed.parts.find((p) => p.name === "fp").record;
  for (let i = 0; i < 120; i++) {
    run.inputNow({ kind: "rebuild", part: "fp", record });
    driver.frame(1 / 60);
  }
  assert.ok(Math.abs(run.seconds - 2) <= 0.001, String(run.seconds));
});

test("a driver created at nonzero T, and paused across previews, keeps the cadence", () => {
  const { run, composed, runtimes } = scene();
  run.runUntil(1); // a seek before the driver exists
  const driver = createDriver(run);
  for (let i = 0; i < 60; i++) { preview(run, i); driver.frame(1 / 60); }
  assert.ok(Math.abs(run.seconds - 2) <= 0.001, String(run.seconds));
  driver.pause();
  for (let i = 0; i < 10; i++) preview(run, i);
  driver.resume();
  for (let i = 0; i < 60; i++) { preview(run, i); driver.frame(1 / 60); }
  assert.ok(Math.abs(run.seconds - 3) <= 0.001, String(run.seconds));
  assert.ok(replay(composed, { runtimes, dev: false }, run.record()).ok);
});

test("an input stamped at a frame's own T leaves the cadence", () => {
  const { run, driver } = scene();
  for (let i = 0; i < 59; i++) driver.frame(1 / 60);
  run.input({ kind: "param", part: "fp", name: "v", value: 2, T: 1 });
  driver.frame(1 / 60);
  assert.equal(run.seconds, 1, "the 60th frame lands on the input's stamp");
  assert.equal(run.params("fp").v, 2, "and applies it");
  for (let i = 0; i < 60; i++) { preview(run, i); driver.frame(1 / 60); }
  assert.ok(Math.abs(run.seconds - 2) <= 0.001, String(run.seconds));
});
