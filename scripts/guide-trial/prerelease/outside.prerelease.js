// The outside checkers (outside/) against their fixtures with the built `wb`: each good Program, and each written a
// second way, passes every check; each broken one fails exactly the check it was built to break. Loopback servers only.
// Run by scripts/prerelease with a release build.
import { describe, test } from "node:test";
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { legOf, VARIANTS } from "../outside/fixtures/variants.js";

const guide = join(dirname(fileURLToPath(import.meta.url)), "..");
const wb = process.env.WB_BIN ?? join(guide, "../../target/release/wb");

/** @param {string} task @param {string} leg @returns {Promise<string>} */
const check = (task, leg) =>
  new Promise((done) => execFile("node", [join(guide, `outside/check-${task}.js`), leg, wb, join(leg, "good.bench"), `${leg}.run`], { maxBuffer: 1e8 }, (_, out, err) => done(out + err)));

describe("outside checkers against their fixtures", { concurrency: 6 }, () => {
  for (const [task, variants] of Object.entries(VARIANTS)) {
    const ran = task === "triage" ? "1,2,3,4,5,6,7,8" : "1,3,4,5,6,7,8";
    for (const v of [{ name: "the good Program", fails: [], edits: [] }, ...variants]) {
      test(`${task}, ${v.name}: ${v.fails.length === 0 ? "passes every check" : `fails check ${v.fails} alone`}`, { skip: existsSync(wb) ? false : `no ${wb}` }, async () => {
        const out = await check(task, legOf(task, /** @type {[string, string][]} */ (v.edits)));
        const lines = out.split("\n").filter((l) => /^(PASS|FAIL) /.test(l));
        assert.deepEqual(lines.map((l) => l.split(" ")[1]).sort().join(), ran, out);
        assert.deepEqual(lines.filter((l) => l.startsWith("FAIL")).map((l) => l.split(" ")[1]), v.fails, out);
      });
    }
  }
});
