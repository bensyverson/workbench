import assert from "node:assert/strict";
import test from "node:test";
import { fanStats, percentile, rmsRadius } from "../stats.js";

test("percentile is the nearest rank", () => {
  const v = [5, 1, 4, 2, 3];
  assert.equal(percentile(v, 50), 3);
  assert.equal(percentile(v, 99), 5);
  assert.equal(percentile(v, 100), 5);
  assert.equal(percentile(v, 1), 1);
  assert.equal(percentile([7], 50), 7);
  assert.throws(() => percentile([], 50));
});

test("rms radius is about the centroid", () => {
  assert.equal(rmsRadius([[11, 0], [9, 0], [10, 1], [10, -1]]), 1);
});

test("a fan's stats keep lost and gained rays apart and never in the errors", () => {
  /** @param {number[]} a @param {number[]} b @param {number[]} h */
  const row = (a, b, h) => [0, 0, ...a, ...b, ...h];
  const rows = [
    ...row([0, 0, 0, 0], [0, 1e-9, 0], [0.001, 0, 0, 0]),
    ...row([1, 1, 0, 0], [1, 1, 0], [1, 1.003, 0, 0]),
    ...row([0, 0, 0, 0], [0, 0, 0], [0, 0, 2, 4]),
    ...row([0, 0, 2, 4], [0, 0, 2], [9, 9, 0, 0]),
    ...row([0, 0, 2, 4], [0, 0, 2], [0, 0, 3, 5]),
    ...row([0, 0, 1, 2], [0, 0, 1], [0, 0, 1, 2]),
  ];
  const s = fanStats(rows);
  assert.equal(s.rays, 6);
  assert.equal(s.compared, 2);
  assert.equal(s.lost, 1);
  assert.equal(s.gained, 1);
  assert.equal(s.otherReason, 1);
  assert.equal(s.floorMismatch, 0);
  assert.ok(Math.abs(s.worstUm - 3) < 1e-9);
  assert.ok(Math.abs(s.medianUm - 1) < 1e-9);
  assert.ok(Math.abs(s.floorWorstUm - 1e-6) < 1e-12);
});
