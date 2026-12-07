import { test } from "node:test";
import assert from "node:assert/strict";
import { createCap } from "../cap.js";
import { WATCHDOG_MS } from "../runner.js";

test("a restart is admitted until the cap is reached within the window, then again once it has passed", () => {
  const cap = createCap(2, 10_000);
  assert.equal(cap.admit(0), true);
  assert.equal(cap.admit(1000), true);
  assert.equal(cap.admit(2000), false);
  assert.equal(cap.admit(20_000), true, "the earlier ones are out of the window");
});

test("a deterministic hang, lost every watchdog period, trips the run-loss cap (3 in 60 s)", () => {
  const cap = createCap(3, 60_000);
  const admitted = [0, 1, 2, 3].map((i) => cap.admit(i * (WATCHDOG_MS + 500)));
  assert.deepEqual(admitted, [true, true, true, false]);
});

test("the window the core's panics use never trips on losses a watchdog period apart", () => {
  const cap = createCap(2, 10_000);
  const admitted = [0, 1, 2, 3].map((i) => cap.admit(i * (WATCHDOG_MS + 500)));
  assert.deepEqual(admitted, [true, true, true, true], "why the run losses have a wider window");
});
