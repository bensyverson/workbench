import { test } from "node:test";
import assert from "node:assert/strict";
import { createRecorder } from "../recorder.js";

/** A clock the test moves. */
function clock() {
  let t = 0;
  return { now: () => t, spend: (/** @type {number} */ ms) => { t += ms; } };
}

test("a frame's gap holds the work done since the frame before, by self time", () => {
  const c = clock();
  const r = createRecorder({ now: c.now });
  r.frame(0);
  r.span("outer", () => { c.spend(10); r.span("inner", () => c.spend(30)); });
  r.blocked(45);
  r.frame(100);
  const [f] = r.report().long;
  assert.equal(f.gap, 100);
  assert.deepEqual(f.self, { outer: 10, inner: 30 });
  assert.equal(f.blocked, 45);
  assert.equal(f.outside, 5);
  assert.equal(f.idle, 55);
});

test("two callbacks of one display frame are one frame", () => {
  const r = createRecorder({ now: () => 0 });
  r.frame(0);
  r.frame(0);
  r.frame(16);
  assert.equal(r.report().totals.frames, 1);
});

test("a gap at or under the cap is no long frame", () => {
  const r = createRecorder({ now: () => 0 });
  r.frame(0);
  r.frame(1000 / 15);
  r.frame(200);
  assert.equal(r.report().totals.frames, 2);
  assert.equal(r.report().totals.long, 1);
});

test("a long frame is put down to its largest share", () => {
  const c = clock();
  const r = createRecorder({ now: c.now });
  r.frame(0);
  r.span("panels", () => c.spend(80));
  r.frame(90);
  r.blocked(75);
  r.frame(180);
  r.frame(400);
  assert.deepEqual(r.report().totals.causes, { panels: 1, "(busy outside the spans)": 1, "(idle: the frame came late)": 1 });
});

test("a capped mark belongs to the interval that just closed, and is counted", () => {
  const r = createRecorder({ now: () => 0 });
  r.frame(0);
  r.frame(200);
  r.capped();
  r.frame(216);
  const { totals, long } = r.report();
  assert.equal(totals.capped, 1);
  assert.equal(long[0].capped, true);
});

test("a span's throw is passed on and its time still counted", () => {
  const c = clock();
  const r = createRecorder({ now: c.now });
  r.frame(0);
  assert.throws(() => r.span("boom", () => { c.spend(3); throw new Error("x"); }), /x/);
  r.span("next", () => c.spend(1));
  r.frame(100);
  assert.deepEqual(r.report().long[0].self, { boom: 3, next: 1 });
});

test("buckets sum frames, work and the largest single span by wall time since the first frame", () => {
  const c = clock();
  const r = createRecorder({ now: c.now, bucketMs: 1000 });
  r.frame(500);
  r.span("a", () => c.spend(4));
  r.frame(600);
  r.span("a", () => c.spend(6));
  r.frame(1600);
  const [one, two] = r.report().buckets;
  assert.deepEqual([one.from, one.frames, one.busy.a, one.max.a, one.gapMax], [0, 1, 4, 4, 100]);
  assert.deepEqual([two.from, two.frames, two.busy.a, two.long], [1000, 1, 6, 1]);
});

test("the long list is bounded, and the totals still count every long frame", () => {
  const r = createRecorder({ now: () => 0, keep: 2 });
  for (let i = 0; i < 6; i++) r.frame(i * 100);
  assert.equal(r.report().long.length, 2);
  assert.equal(r.report().totals.long, 5);
});
