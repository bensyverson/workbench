// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// BJBqFL: the first millisecond after T was (floor(T * 1000) + 1) / 1000 in floats, which is T itself where T * 1000 falls just under a whole
// number (32.3 * 1000 is 32299.999999999996): a key or Control input at such a T threw and was lost.
import { test } from "node:test";
import assert from "node:assert/strict";
import { q, cmp, fromNumber } from "../../define/rational.js";
import { msAfter, msFloor } from "../instant.js";
import { synthPage } from "../fixtures/controls-bench.js";

const SWEEP = 600_000;

test("BJBqFL. msAfter is strictly after T and on the millisecond grid for every whole millisecond up to 600,000, and between them", () => {
  for (let ms = 0; ms <= SWEEP; ms++) {
    const T = fromNumber(ms / 1000); // the rational a float T means, as the run reads one
    assert.equal(cmp(T, q(ms, 1000)), 0, `T = ${ms} ms reads back exactly`);
    for (const t of [T, q(2 * ms + 1, 2000)]) { // a millisecond, and half way to the next
      const after = msAfter(t);
      const stamp = fromNumber(after);
      if (!(cmp(stamp, t) > 0) || cmp(stamp, q(msFloor(t) + 1, 1000)) !== 0) assert.fail(`after ${t.n}/${t.d}: ${after}`);
    }
  }
});

test("BJBqFL. msFloor is the exact floor in milliseconds", () => {
  assert.equal(msFloor(q(323, 10)), 32300);
  assert.equal(msFloor(q(1, 3)), 333);
  assert.equal(msFloor(q(0)), 0);
});

test("BJBqFL. a key pressed when the run stands at 32.3 s is logged after it, not thrown", () => {
  const { page: pg } = synthPage();
  pg.unlock();
  pg.run.runUntil(32.3);
  pg.driver.pause();
  assert.doesNotThrow(() => pg.key({ type: "keydown", code: "KeyA" }));
  const [entry] = pg.run.log.inputs.filter((e) => e.kind === "control");
  assert.ok(entry, "the input was logged");
  const [n, d = "1"] = String(entry.T).split("/");
  assert.ok(cmp(q(Number(n), Number(d)), q(323, 10)) > 0, `stamped ${entry.T}`);
});
