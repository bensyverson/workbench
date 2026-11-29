// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// How a Grip's drag ends without a commit (issue Afg8h5): `cancel()` drops the drag and its preview, putting the value
// or the record it began on in force again through the log; the desk drops a drag whose part's record changed under
// it, and every drag when the host says the run moved (`page.dropDrags()`). The lens bench, and the desk over stubs.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createGripDesk } from "../grip-desk.js";
import { lensPage } from "../fixtures/controls-bench.js";

/** The desk over stubs: part `b` with one radius Grip; `force` is the record in force, which a test swaps. */
function desk() {
  const previews = [], restores = [];
  const force = { record: { id: 0 } };
  const ui = { grips: { radius: { kind: "length", each: "lenses", to: "to", at: "at", axis: "axis" } }, views: { bench: { frame: "px" } } };
  const compiled = { value: (what, item) => ({ "grips.radius.to": item.to, "grips.radius.at": item.at, "grips.radius.axis": [1, 0] })[what] };
  const g = createGripDesk({
    composed: { parts: [{ name: "page", dialect: "page" }, { name: "b", dialect: "lens" }] },
    uiOfPart: (part) => (part === "b" ? ui : null),
    compiledOf: () => compiled,
    state: () => ({ lenses: [{ to: "arg.b.lens#0:0.radius", at: [5, 6] }] }),
    params: () => ({}),
    view: () => null,
    composedNow: () => ({ parts: [{ name: "b", record: force.record }] }),
    siteOf: () => ({ value: 10, min: 0, max: 40 }),
    writeProblem: () => null,
    // a preview puts a record of its own in force, as a logged rebuild does
    preview: (part, to, value) => { previews.push(value); force.record = { id: previews.length }; return true; },
    restore: (part, to, value, record) => { restores.push({ part, to, value, record }); force.record = record; },
    report: () => {},
    now: () => "0",
  });
  return { g, previews, restores, force };
}
const REF = { part: "b", grip: "radius", index: 0 };

test("a cancelled drag puts the value and the record it began on back, once, and is over", () => {
  const { g, previews, restores, force } = desk();
  const began = force.record;
  const drag = g.grab(REF, [0, 0]);
  drag.move([5, 0]);
  g.flush();
  drag.move([9, 0]);
  assert.equal(drag.live, true);
  drag.cancel();
  assert.deepEqual(restores, [{ part: "b", to: "arg.b.lens#0:0.radius", value: 10, record: began }]);
  assert.equal(drag.live, false);
  drag.move([20, 0]); g.flush(); drag.cancel();
  assert.deepEqual(previews, [15], "the move waiting at the cancel was dropped, and a later one is ignored");
  assert.equal(restores.length, 1);
  assert.equal(drag.release(), null, "a cancelled drag commits nothing");
});

test("a drag cancelled before any preview was logged restores nothing", () => {
  const { g, previews, restores } = desk();
  const drag = g.grab(REF, [0, 0]);
  drag.move([5, 0]);
  drag.cancel();
  g.flush();
  assert.deepEqual([previews, restores], [[], []]);
});

test("a drag goes on while the record in force is the one it left, and releases its commit (what a drop must not break)", () => {
  const { g } = desk();
  const drag = g.grab(REF, [0, 0]);
  drag.move([5, 0]); g.flush();
  drag.move([8, 0]); g.flush();
  assert.equal(drag.live, true);
  drag.move([12, 0]);
  assert.deepEqual(drag.release(), { to: "arg.b.lens#0:0.radius", value: 22 });
  assert.equal(drag.live, false);
});

test("a drag whose part's record changed under it is dropped: no preview, no restore, no commit", () => {
  const { g, previews, restores, force } = desk();
  const drag = g.grab(REF, [0, 0]);
  drag.move([5, 0]); g.flush();
  force.record = { id: "another text" };
  drag.move([9, 0]);
  g.flush();
  assert.deepEqual(previews, [15], "the stale drag previews nothing more");
  assert.equal(drag.live, false);
  assert.equal(drag.release(), null);
  drag.cancel();
  assert.deepEqual(restores, [], "and a cancel of it restores nothing: the old record is not the truth any more");
});

test("desk.drop() drops every drag in flight and logs nothing", () => {
  const { g, previews, restores } = desk();
  const drag = g.grab(REF, [0, 0]);
  drag.move([5, 0]); g.flush();
  drag.move([9, 0]);
  g.drop();
  g.flush();
  assert.equal(drag.live, false);
  assert.deepEqual([previews, restores], [[15], []]);
  // a new drag of the Grip is its own
  const next = g.grab(REF, [0, 0]);
  next.move([1, 0]);
  assert.deepEqual(next.release(), { to: "arg.b.lens#0:0.radius", value: 11 });
});

test("on a page, an arg Grip's cancel logs a rebuild of the record the drag began on, itself", () => {
  const { page: pg, f } = lensPage();
  pg.unlock(); pg.start();
  f.tick(0); f.tick(16);
  const began = pg.run.composed.parts.find((p) => p.name === "b").record;
  const drag = pg.grab({ part: "b", grip: "radius", index: 0 }, [50, 50]);
  drag.move([55, 50]);
  f.tick(32);
  assert.equal(pg.run.composed.parts.find((p) => p.name === "b").record.surface[0].radius, 15);
  drag.cancel();
  const rebuilds = pg.run.log.inputs.filter((e) => e.kind === "rebuild");
  assert.equal(rebuilds.length, 2, "the preview, then the way back");
  assert.equal(rebuilds[1].record.surface[0].radius, 10);
  assert.equal(pg.run.composed.parts.find((p) => p.name === "b").record, began);
  f.tick(48);
  assert.equal(pg.run.log.inputs.filter((e) => e.kind === "rebuild").length, 2, "nothing of the drag is left to flush");
  // the Grip can be taken again, from its own value
  const again = pg.grab({ part: "b", grip: "radius", index: 0 }, [50, 50]);
  again.move([52, 50]);
  assert.deepEqual(again.release(), { to: "arg.b.surface#0:0.radius", value: 12 });
});

test("on a page, a param Grip's cancel logs the param's value before the drag", () => {
  const { page: pg, f } = lensPage({ grips: { focus: { kind: "length", at: () => [10, 10], axis: () => [1, 0], to: () => "param.focus" } } });
  pg.unlock(); pg.start();
  f.tick(0); f.tick(16);
  const was = pg.run.params("b").focus;
  const drag = pg.grab({ part: "b", grip: "focus", index: 0 }, [10, 10]);
  drag.move([12, 10]);
  f.tick(32);
  assert.equal(pg.run.params("b").focus, was + 2);
  drag.cancel();
  assert.deepEqual(pg.run.log.inputs.filter((e) => e.kind === "param").map((e) => e.value), [was + 2, was]);
  assert.equal(pg.run.params("b").focus, was);
});

test("page.dropDrags() ends a drag without a log entry, and its release is null", () => {
  const { page: pg, f } = lensPage();
  pg.unlock(); pg.start();
  f.tick(0); f.tick(16);
  const drag = pg.grab({ part: "b", grip: "radius", index: 0 }, [50, 50]);
  drag.move([55, 50]);
  const logged = pg.run.log.inputs.length;
  pg.dropDrags();
  assert.equal(drag.release(), null);
  assert.equal(pg.run.log.inputs.filter((e) => e.kind !== "frame").length, pg.run.log.inputs.slice(0, logged).filter((e) => e.kind !== "frame").length);
});
