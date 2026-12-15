// The large seeded run of the regex differential test. WB_SEED replays a failure; a failure
// names the seed.

import test from "node:test";
import assert from "node:assert/strict";
import { runDiff } from "../regex-diff.mjs";

test("a large seeded run shows no divergence from V8", async () => {
  const seed = Number(process.env.WB_SEED ?? "42");
  const { checked, divergences } = await runDiff({ seed, count: 100_000 });
  const report = divergences
    .slice(0, 10)
    .map((d) => JSON.stringify(d))
    .join("\n");
  assert.equal(divergences.length, 0, `seed ${seed}, ${divergences.length} of ${checked} cases diverge:\n${report}`);
});
