// The long form of test/settle-walk.test.js: 400 seeded walks of 24 calls on each of a tick clock, display frames and
// a composition with no param wire, over 9,600 questions on each (test/settle-walk.js).
import { test } from "node:test";
import assert from "node:assert/strict";
import { settleWalk } from "../test/settle-walk.js";

for (const clock of /** @type {const} */ (["tick", "frame", "alone"])) {
  test(`no question changes the run or disagrees with the call: 400 walks, ${clock}`, () => {
    const counts = { questions: 0, behind: 0, refused: 0, taken: 0 };
    for (let seed = 3001; seed <= 3400; seed++) {
      const c = settleWalk(clock, seed, 24);
      for (const k of /** @type {const} */ (["questions", "behind", "refused", "taken"])) counts[k] += c[k];
    }
    assert.ok(counts.questions >= 9600 && counts.behind > 800 && counts.refused > 200 && counts.taken > 800, JSON.stringify(counts));
  });
}
