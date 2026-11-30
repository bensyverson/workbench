// The re-plan on rebuild (kit/workbench README, "Edges"; Ben's ruling,
// 2026-11-27; leaves Wd9nH5 and QqirvU): after a rebuild that changes a part's record, kit/run plans every wire's
// conversions again from the composed record's `frames`, with each Dialect's edges(record) and each "fit" or anchored
// edge computed for the records now in force. A plan that fails
// fails the rebuild: the previous revision runs on, and the build event carries the S diagnostic. Records already
// queued keep the conversion they got when they crossed. The build event names each edge that moved.

import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun, replay } from "../index.js";
import { list } from "../../define/index.js";
import { workbench } from "../../workbench/index.js";
import { fitEdge } from "../../seam/index.js";
import { mazeKit, fxKit, rightAt, tiny, CORRIDOR, STEER, SPAWN, composedFrom } from "./helpers.js";

const LONG = ["#########", "#..cc.cc#", "#########"];
/** The seams maze's cell extent for a grid. @param {string[]} g */
const cells = (g) => ({ min: [-0.5, -0.5], max: [g[0].length - 0.5, g.length - 0.5] });
const BOUNDS = { min: [0, 0], max: [320, 320] };

/** The coin bursts on the corridor with a "fit" edge (its scale follows the grid's size); fx steps every 1/4 s. */
function fitBursts() {
  const M = mazeKit(), F = fxKit({ clock: { tick: 1 / 4 }, max: 16 });
  const l = /** @type {any} */ (M.grammar("level").grid(CORRIDOR).control(STEER));
  const f = /** @type {any} */ (F.grammar("fx").bounds({ width: 320, height: 320 }).emitter("pop", { x: 160, y: 160, trigger: "burst" }).rate("(t, live) => 0").spawn(SPAWN));
  const runtimes = [M.runtime, F.runtime];
  const composed = composedFrom(workbench("fit-bursts").part(l).part(f).edge(l.frame.cell, f.frame.px, "fit").wire(l.out.picked, f.in.burst).show("state"));
  const long = /** @type {any} */ (M.grammar("level").grid(LONG).control(STEER)).build();
  const inputs = [rightAt(0), { kind: "rebuild", T: 0.2, part: "level", record: long }, rightAt(0.2)];
  return { composed, runtimes, inputs, long };
}
/** A cell point by an edge. @param {{ scale: number[], offset: number[] }} e @param {number[]} p */
const by = (e, p) => p.map((v, i) => v * e.scale[i] + e.offset[i]);

test("Wd9nH5: a rebuild that changes an extent moves a fit edge: records sent after it convert by the new fit, one queued before keeps the old", () => {
  const { composed, runtimes, inputs } = fitBursts();
  const run = createRun(composed, { runtimes, inputs });
  run.runUntil(1);
  assert.equal(run.builds[0].ok, true);
  const before = fitEdge(cells(CORRIDOR), BOUNDS), after = fitEdge(cells(LONG), BOUNDS);
  const seen = run.state("fx").seen.map((/** @type {any} */ s) => [s.T, s.x, s.y]);
  // the pick at 1/8 crossed under the corridor's fit; the long grid's picks at 3/8, 1/2, 3/4 and 7/8 under its own
  const want = [[0.25, ...by(before, [3, 1])], [0.5, ...by(after, [3, 1])], [0.5, ...by(after, [4, 1])], [0.75, ...by(after, [6, 1])], [1, ...by(after, [7, 1])]];
  assert.equal(seen.length, want.length, JSON.stringify(seen));
  seen.forEach((/** @type {number[]} */ s, /** @type {number} */ i) => s.forEach((v, j) => assert.ok(Math.abs(v - want[i][j]) < 1e-9, `record ${i}: ${JSON.stringify(s)} against ${JSON.stringify(want[i])}`)));
});

test("a rebuild that changes an extent moves an anchored edge: a point sent after it lands by the new offset, one queued before keeps the old", () => {
  // the cells at 10 px each, their box's max corner on the bounds' max corner: the offset is 320 less the scaled box's max
  const M = mazeKit(), F = fxKit({ clock: { tick: 1 / 4 }, max: 16 });
  const l = /** @type {any} */ (M.grammar("level").grid(CORRIDOR).control(STEER));
  const f = /** @type {any} */ (F.grammar("fx").bounds({ width: 320, height: 320 }).emitter("pop", { x: 160, y: 160, trigger: "burst" }).rate("(t, live) => 0").spawn(SPAWN));
  const runtimes = [M.runtime, F.runtime];
  const composed = composedFrom(workbench("anchored-bursts").part(l).part(f).edge(l.frame.cell, f.frame.px, { scale: 10, anchor: "max" }).wire(l.out.picked, f.in.burst).show("state"));
  const long = /** @type {any} */ (M.grammar("level").grid(LONG).control(STEER)).build();
  const run = createRun(composed, { runtimes, inputs: [rightAt(0), { kind: "rebuild", T: 0.2, part: "level", record: long }, rightAt(0.2)] });
  run.runUntil(1);
  assert.equal(run.builds[0].ok, true);
  /** @param {string[]} g */
  const anchored = (g) => ({ scale: [10, 10], offset: [320 - cells(g).max[0] * 10, 320 - cells(g).max[1] * 10] });
  const before = anchored(CORRIDOR), after = anchored(LONG);
  assert.deepEqual([before.offset, after.offset], [[255, 295], [235, 295]]);
  const seen = run.state("fx").seen.map((/** @type {any} */ s) => [s.T, s.x, s.y]);
  assert.deepEqual(seen, [[0.25, ...by(before, [3, 1])], [0.5, ...by(after, [3, 1])], [0.5, ...by(after, [4, 1])], [0.75, ...by(after, [6, 1])], [1, ...by(after, [7, 1])]]);
  assert.deepEqual(run.builds[0].edges, [{ from: "level.cell", to: "fx.px", before, after }]);
  assert.deepEqual(run.composed.frames.map((/** @type {any} */ x) => x.edge), [after], "the glue edge in force is the one computed for the record in force");
});

test("the build event names each edge that moved, { from, to, before, after }, and the why text says so; a rebuild that keeps the key moves none", () => {
  const { composed, runtimes, inputs } = fitBursts();
  const run = createRun(composed, { runtimes, inputs });
  run.runUntil(1);
  const e = /** @type {any} */ (run.builds[0]);
  assert.deepEqual(e.edges.map((/** @type {any} */ x) => [x.from, x.to]), [["level.cell", "fx.px"]]);
  const near = (/** @type {number[]} */ a, /** @type {number[]} */ b) => a.every((v, i) => Math.abs(v - b[i]) < 1e-9);
  assert.ok(near(e.edges[0].before.scale, fitEdge(cells(CORRIDOR), BOUNDS).scale) && near(e.edges[0].after.scale, fitEdge(cells(LONG), BOUNDS).scale));
  assert.match(run.why("level"), /edges: +level\.cell → fx\.px \{ scale: [\d.]+, offset: \[[\d., ]+\] \} → \{ scale: [\d.]+, offset: \[[\d., ]+\] \}/);
  const same = createRun(composed, { runtimes, inputs: [{ kind: "rebuild", T: 0.1, part: "level", record: structuredClone(composed.parts[0].record) }] });
  same.runUntil(0.5);
  assert.equal(/** @type {any} */ (same.builds[0]).edges, undefined);
});

test("run.composed is the composed record in force: each part's record now, and each wire's conversions as last planned", () => {
  const { composed, runtimes, inputs, long } = fitBursts();
  const run = createRun(composed, { runtimes, inputs });
  assert.deepEqual(run.composed.wires[0].convert, composed.wires[0].convert);
  run.runUntil(1);
  assert.deepEqual(run.composed.parts[0].record, long);
  assert.deepEqual(run.composed.wires[0].convert[0].scale, fitEdge(cells(LONG), BOUNDS).scale);
  assert.deepEqual(composed.wires[0].convert[0].scale, fitEdge(cells(CORRIDOR), BOUNDS).scale, "the record given is never changed");
});

test('a rebuild that changes an extent moves a "stretch" edge: each axis follows its own extent', () => {
  const { inputs, long } = fitBursts();
  const M = mazeKit(), F = fxKit({ clock: { tick: 1 / 4 }, max: 16 });
  const l = /** @type {any} */ (M.grammar("level").grid(CORRIDOR).control(STEER));
  const f = /** @type {any} */ (F.grammar("fx").bounds({ width: 320, height: 320 }).emitter("pop", { x: 160, y: 160, trigger: "burst" }).rate("(t, live) => 0").spawn(SPAWN));
  const composed = composedFrom(workbench("stretch-bursts").part(l).part(f).edge(l.frame.cell, f.frame.px, "stretch").wire(l.out.picked, f.in.burst).show("state"));
  /** The cells' box, from -0.5, onto the 320 × 320 bounds. @param {string[]} g */
  const stretched = (g) => ({ scale: [320 / g[0].length, 320 / g.length], offset: [160 / g[0].length, 160 / g.length] });
  const run = createRun(composed, { runtimes: [M.runtime, F.runtime], inputs });
  run.runUntil(1);
  assert.equal(run.builds[0].ok, true);
  assert.deepEqual(run.composed.parts[0].record, long);
  const near = (/** @type {number[]} */ a, /** @type {number[]} */ b) => a.every((v, i) => Math.abs(v - b[i]) < 1e-9);
  const before = stretched(CORRIDOR), after = stretched(LONG), moved = /** @type {any} */ (run.builds[0]).edges[0];
  assert.ok(near(composed.frames[0].edge.scale, before.scale) && near(composed.frames[0].edge.offset, before.offset), JSON.stringify(composed.frames[0].edge));
  assert.ok(near(moved.after.scale, after.scale) && near(moved.after.offset, after.offset), JSON.stringify(moved));
  assert.ok(near(run.composed.wires[0].convert[0].scale, after.scale));
});

test("a replay plans the same, and a rewind past the rebuild restores the earlier plan with the earlier record", () => {
  const { composed, runtimes, inputs } = fitBursts();
  const run = createRun(composed, { runtimes, inputs });
  run.runUntil(1);
  const straight = run.state("fx").seen;
  assert.equal(replay(composed, { runtimes }, run.record()).ok, true);
  // back to 1/2: the checkpoint at 0 (before the rebuild) is restored, then the log is run again, the rebuild with it
  run.rewind(0.5);
  run.runUntil(1);
  assert.deepEqual(run.state("fx").seen, straight);
  // back before the rebuild: the plan is the record's own again (a rewind drops the inputs after its target)
  run.rewind(0.125);
  assert.deepEqual(run.composed.wires[0].convert, composed.wires[0].convert);
  assert.deepEqual(run.composed.parts[0].record, composed.parts[0].record);
});

/** A part `a` whose cell → px edge is its record's size, wired to `b` in its q; `.edge(a.px, b.q)`, and with `loop` a second path a.cell → b.q. @param {{ loop?: boolean }} [o] */
function edged(o = {}) {
  const A = tiny("ed", {
    state: { n: "f64" }, inputs: false,
    frames: { cell: { dims: 2, note: "cells" }, px: { dims: 2, note: "pixels" } },
    edges: (/** @type {any} */ r) => [{ from: "cell", to: "px", scale: r.size, offset: 0 }],
    ports: { out: { e: { seam: "Event<{ at: point2@cell }>" } } },
  }, { clock: () => ({ tick: 1 / 4 }), init: () => ({ n: 0 }), step: (/** @type {any} */ s, /** @type {any} */ c) => { c.events.e.push({ at: [1, 1] }); return { n: s.n + 1 }; }, events: { out: { e: 1 } } });
  const B = tiny("eb", { state: { got: list("f64", 1000) }, inputs: false, frames: { q: { dims: 2, note: "q" } }, ports: { in: { e: { seam: "Event<{ at: point2@q }>" } } } },
    { clock: () => ({ tick: 1 / 4 }), init: () => ({ got: [] }), step: (/** @type {any} */ s, /** @type {any} */ c) => ({ got: [...s.got, ...c.inputs.e.map((/** @type {any} */ r) => r.at[0])] }), events: { in: { e: 4 } } });
  const a = /** @type {any} */ (A.grammar("a")).size(2), b = /** @type {any} */ (B.grammar("b"));
  let c = workbench("edged").part(a).part(b);
  if (o.loop) c = c.edge(a.frame.cell, b.frame.q, { scale: 2 });
  c = c.edge(a.frame.px, b.frame.q, { scale: 1 }).wire(a.out.e, b.in.e).show("state");
  const runtimes = [A.runtime, B.runtime];
  return { composed: composedFrom(c), runtimes, size: (/** @type {number} */ n) => /** @type {any} */ (A.grammar("a")).size(n).build() };
}

test("a Dialect's edges(record) follow a rebuild: the record's new size scales what crosses after it", () => {
  const { composed, runtimes, size } = edged();
  const run = createRun(composed, { runtimes, inputs: [{ kind: "rebuild", T: 0.3, part: "a", record: size(5) }] });
  run.runUntil(1);
  assert.equal(run.builds[0].ok, true);
  // a steps at 0 and 1/4 (×2), is rebuilt at 0.3, then steps at 1/2, 3/4 and 1 (×5); b takes each at its own step
  assert.deepEqual(run.state("b").got, [2, 2, 5, 5, 5]);
  assert.deepEqual(/** @type {any} */ (run.builds[0]).edges.map((/** @type {any} */ x) => [x.from, x.to, x.before.scale[0], x.after.scale[0]]), [["a.cell", "a.px", 2, 5]]);
});

test("a re-plan that fails (two paths that now disagree, S253) fails the rebuild: the previous revision runs on with its conversions", () => {
  const { composed, runtimes, size } = edged({ loop: true });
  const run = createRun(composed, { runtimes, inputs: [{ kind: "rebuild", T: 0.3, part: "a", record: size(3) }] });
  run.runUntil(1);
  const e = run.builds[0];
  assert.equal(e.ok, false);
  assert.deepEqual(e.diagnostics.map((/** @type {any} */ d) => d.code), ["S253"]);
  assert.match(/** @type {any} */ (e.diagnostics[0]).message, /disagree|another path/);
  assert.equal(run.snapshot("a").revision, 1);
  assert.deepEqual(run.state("b").got, [2, 2, 2, 2, 2]);
  assert.deepEqual(run.composed.parts[0].record, composed.parts[0].record);
  assert.match(run.why("a"), /FAILED[\s\S]*S253/);
});
