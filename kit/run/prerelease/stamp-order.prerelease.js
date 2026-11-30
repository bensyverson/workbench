// The long form of test/stamp-order.test.js's walks: 2,000 seeded walks of 24 calls, headless and as a display run,
// each replayed after every call (test/stamp-order-walk.js).
import { test } from "node:test";
import assert from "node:assert/strict";
import { stampWalk } from "../test/stamp-order-walk.js";

for (const display of [false, true]) {
  test(`rebuilds that change clocks under a param wire replay after every call: 2,000 walks${display ? " (display frames)" : ""}`, () => {
    const total = { sameStamp: 0, demandOnly: 0, wired: 0 };
    for (let seed = 1001; seed <= 3000; seed++) {
      const c = stampWalk(seed, 24, display);
      for (const k of /** @type {const} */ (["sameStamp", "demandOnly", "wired"])) total[k] += c[k];
    }
    assert.ok(total.sameStamp > 8000 && total.demandOnly > 500 && total.wired > 5000, JSON.stringify(total));
  });
}
