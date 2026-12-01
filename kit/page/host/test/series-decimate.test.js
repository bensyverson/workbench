// i3JLFj: a trace chart shows a run's whole history from a bounded number of points, a min and a max per bucket, so a
// draw costs the same at any age and a one-sample spike never disappears from the chart.
import { test } from "node:test";
import assert from "node:assert/strict";
import { SeriesStore } from "../ui-eval.js";
import { VIEW_POINTS } from "../series-decimate.js";

/** A sawtooth with one spike and one dip, fed one point a "frame". @param {number} n */
function feed(n, { spike = 54_321, dip = 77_777 } = {}) {
  const s = new SeriesStore();
  for (let i = 0; i < n; i++) s.add("k", i / 60, i === spike ? 1000 : i === dip ? -1000 : i % 50);
  return s;
}

test("i3JLFj. a long series is shown from a bounded number of points that keep the spike, the dip, the first and the last", () => {
  const n = 300_000;
  const s = feed(n);
  const v = s.view("k");
  assert.ok(v.length <= VIEW_POINTS, `${v.length} points for ${n}`);
  assert.ok(v.length > 100, "still a chart, not a stub");
  assert.equal(Math.max(...v.map((p) => p.y)), 1000, "the spike is drawn");
  assert.equal(Math.min(...v.map((p) => p.y)), -1000, "the dip is drawn");
  assert.deepEqual(v[0], { T: 0, y: 0 }, "starts at the first point");
  assert.deepEqual(v.at(-1), { T: (n - 1) / 60, y: (n - 1) % 50 }, "ends at the latest point");
  for (let i = 1; i < v.length; i++) assert.ok(v[i].T >= v[i - 1].T, "in time order");
  assert.equal(s.get("k").length, n, "the stored series is whole");
});

test("i3JLFj. the bound holds at every length, and a short series is shown exactly", () => {
  for (const n of [1, 2, 10, 500, VIEW_POINTS, VIEW_POINTS + 1, 5_000, 40_000]) {
    const s = feed(n, { spike: 3, dip: 4 });
    const v = s.view("k");
    assert.ok(v.length <= VIEW_POINTS, `${v.length} points for ${n}`);
    if (n <= VIEW_POINTS) assert.deepEqual(v, s.get("k"), `${n} points are shown as they are`);
  }
});

test("i3JLFj. a rewind drops the points past it from the shown history too, and a changed value at the same T replaces the last", () => {
  const s = feed(20_000, { spike: 15_000, dip: 100 });
  assert.equal(Math.max(...s.view("k").map((p) => p.y)), 1000);
  s.add("k", 10_000 / 60, 7); // a rewind: later points are not the run's
  const v = s.view("k");
  assert.equal(Math.max(...v.map((p) => p.y)), 49, "the spike was past the rewind");
  assert.equal(Math.min(...v.map((p) => p.y)), -1000, "the dip was before it");
  assert.deepEqual(v.at(-1), { T: 10_000 / 60, y: 7 });
  s.add("k", 10_000 / 60, 9); // paused: the same instant again, with another value
  assert.deepEqual(s.view("k").at(-1), { T: 10_000 / 60, y: 9 });
  s.add("k", 10_000 / 60, 9);
  assert.equal(s.view("k").at(-1)?.y, 9);
});

test("i3JLFj. a windowed series keeps its window and shows what it holds", () => {
  const s = new SeriesStore();
  for (let i = 0; i < 1000; i++) s.add("w", i, i, 10);
  assert.equal(s.view("w").length, 11);
  assert.deepEqual(s.view("w"), s.get("w"));
});
