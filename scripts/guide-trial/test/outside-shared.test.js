// The judging the three tasks share (outside/shared.js), on canned results: check 4's verdict on a replay, and the
// search for a secret, which must fail a leak and fail when it could not have found one.
import { test } from "node:test";
import assert from "node:assert/strict";
import { leaks, replayProblem } from "../outside/shared.js";

test("a replay passes on exit 0, fails on a difference, and says when the engine fell back", () => {
  assert.deepEqual(replayProblem("c", 0, "replayed: same state hashes"), {});
  assert.match(replayProblem("tree", 1, "N005 the hash differs at 3").problem ?? "", /tree: N005/);
  assert.match(replayProblem("c", 0, "note: fell back to ir, then replayed").note ?? "", /fell back/);
});

test("a value in any surface fails, as does a search over a page never made", () => {
  assert.deepEqual(leaks("s3cret-value", { stdout: "a", bundle: "b" }, true), []);
  assert.match(leaks("s3cret-value", { stdout: "a", store: "x s3cret-value" }, true).join(), /store/);
  assert.match(leaks("s3cret-value", { stdout: "a" }, false).join(), /no page/);
  assert.match(leaks("", { stdout: "a" }, true).join(), /planted/);
});
