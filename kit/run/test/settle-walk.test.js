// The short form of prerelease/settle-walk.prerelease.js: seeded walks that ask run.refusal after every call and check
// that no question changes the run, that run.inputNow answers what the question did and applies what it takes, and that
// the log replays, params included (test/settle-walk.js).
import { test } from "node:test";
import assert from "node:assert/strict";
import { settleWalk } from "./settle-walk.js";

for (const clock of /** @type {const} */ (["tick", "frame", "alone"])) {
  test(`no question changes the run or disagrees with the call: 10 walks, ${clock}`, () => {
    const counts = { questions: 0, behind: 0, refused: 0, taken: 0 };
    for (let seed = 2001; seed <= 2010; seed++) {
      const c = settleWalk(clock, seed, 20);
      for (const k of /** @type {const} */ (["questions", "behind", "refused", "taken"])) counts[k] += c[k];
    }
    assert.ok(counts.behind > 20 && counts.refused > 4 && counts.taken > 12, JSON.stringify(counts));
  });
}
