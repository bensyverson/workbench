// The npm test sample of the regex differential against V8: a fixed seed, so a red sample always
// replays the same cases. The large run is prerelease/regex-diff.prerelease.js.

import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { CORPUS, corpus } from "./corpus.mjs";
import { runDiff } from "./regex-diff.mjs";

test("the hand corpus is what V8 gives today", () => {
  assert.equal(readFileSync(CORPUS, "utf8"), corpus(), "run node scripts/regex-diff/corpus.mjs");
});

test("a seeded sample gives V8's answers", async () => {
  const { checked, divergences } = await runDiff({ seed: 20261214, count: 1000 });
  const report = divergences
    .slice(0, 5)
    .map((d) => JSON.stringify(d))
    .join("\n");
  assert.equal(divergences.length, 0, `${divergences.length} of ${checked} cases diverge:\n${report}`);
});
