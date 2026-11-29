// A number's run time is monotone: a later float is never an earlier time (5Srndk, reviewer-ledger-87), so a host's
// slider and clock can hand the run any floats and the order they mean is the order the run keeps.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun } from "../index.js";
import { bursts, rightAt } from "./helpers.js";
import { cmp, qText } from "../../define/rational.js";

import { toQ } from "../seconds.js";

const timeOf = (/** @type {number} */ x) => toQ(x);

/** A seeded stream, so a failure replays. */
const lcg = (/** @type {number} */ seed) => () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 2 ** 32;

test("a float a little past 1/3 is not an earlier time than 1/3, and an input at it is not refused after the 1/3 instant", () => {
  assert.ok(cmp(timeOf(0.3333334), timeOf(1 / 3)) >= 0, `${qText(timeOf(0.3333334))} against 1/3`);
  const { composed, runtimes } = bursts({ tick: 1 / 3 });
  const run = createRun(composed, { runtimes });
  run.runUntil(1 / 3);
  assert.equal(qText(run.T), "1/3");
  assert.doesNotThrow(() => run.input({ ...rightAt(0), T: 0.3333334 }));
});

test("x < y gives toQ(x) <= toQ(y) across floats near small-denominator rationals, and the same float the same rational", () => {
  const next = lcg(7);
  /** @type {number[]} */
  const xs = [];
  for (const [n, d] of [[1, 3], [1, 10], [1, 60], [7, 60], [1, 7], [2, 3], [1, 1000], [59, 60]]) {
    const c = n / d;
    for (const off of [0, 1e-15, 1e-13, 1e-12, 5e-12, 1e-10, 1e-9, 1e-8, 1e-7, 4e-7, 6e-7, 1e-6, 3e-6]) xs.push(c - off, c + off);
  }
  for (let i = 0; i < 400; i++) xs.push(next() * 3);
  for (let i = 0; i < 5000; i++) xs.push(next() * 0.01);
  for (const c of [1 / 3, 1 / 60, 3 / 1000]) for (let i = -300; i <= 300; i++) xs.push(c + i * 1e-8);
  xs.sort((a, b) => a - b);
  let prev = timeOf(xs[0]);
  for (const x of xs.slice(1)) {
    const t = timeOf(x);
    assert.ok(cmp(prev, t) <= 0, `toQ(${x}) = ${qText(t)} is before the previous float's ${qText(prev)}`);
    prev = t;
  }
  assert.deepEqual(timeOf(0.3333334), timeOf(0.3333334));
});

test("a small-denominator rational written as a float is still exactly that rational", () => {
  for (const [n, d] of [[1, 3], [1, 10], [1, 60], [7, 60], [1, 7], [2, 3], [1, 1000], [59, 60], [3, 1], [1, 120]]) {
    const text = d === 1 ? String(n) : `${n}/${d}`;
    assert.equal(qText(timeOf(n / d)), text, text);
    assert.equal(qText(timeOf(n / d + 1e-13)), text, `${text} + 1e-13`);
  }
});

test("any finite time of at least 0 is accepted, a negative one says 'at least 0', and a non-finite one says it is not a time", () => {
  for (const x of [0, 1e-300, 5e-324, 1e-7, 0.5, 123456.789, 2 ** 31 + 0.3, 2 ** 40 + 0.5, 1e15, Number.MAX_SAFE_INTEGER]) assert.doesNotThrow(() => timeOf(x), String(x));
  assert.ok(cmp(timeOf(2 ** 40 + 0.5), timeOf(2 ** 40)) >= 0);
  for (const x of [-Math.PI * 1e-7, -1e-300, -0.5, -1]) assert.throws(() => timeOf(x), /at least 0/, String(x));
  for (const x of [NaN, Infinity, -Infinity]) assert.throws(() => timeOf(x), /is not a time/, String(x));
});
