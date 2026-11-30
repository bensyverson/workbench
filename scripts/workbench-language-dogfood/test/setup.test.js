// What a leg of the dogfood is given, and its check run as the leg runs it.

import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setupLeg } from "../setup.js";
import { TASKS } from "../tasks.js";

/** Sets a leg up in a fresh temporary folder, removed when the test ends. */
async function leg(/** @type {import("node:test").TestContext} */ t, /** @type {keyof typeof TASKS} */ task) {
  const parent = mkdtempSync(join(tmpdir(), "wblang-"));
  t.after(() => rmSync(parent, { recursive: true, force: true }));
  const dir = join(parent, "leg");
  await setupLeg(dir, task);
  return { dir, read: (/** @type {string} */ f) => readFileSync(join(dir, f), "utf8") };
}

test("a leg gets its task, the rules, the kit's pages, the cut draft and the check, and nothing of another task", async (t) => {
  const { dir, read } = await leg(t, "studio");
  assert.deepEqual(readdirSync(dir).sort(), ["check.sh", "docs", "draft-api.md", "refs", "rules.md", "task.md"]);
  for (const f of ["START.md", "API.md", "docs/record.md", "define/README.md", "seam/README.md", "view/README.md"]) assert.ok(existsSync(join(dir, "docs/kit", f)), f);
  assert.deepEqual(readdirSync(join(dir, "refs")).sort(), TASKS.studio.packages.map((p) => `${p}.md`).sort());
  assert.match(read("task.md"), /makes four finished Programs a studio/);
});

test("the cut draft holds the draft's API and none of its record notes or its questions for the leg", async (t) => {
  const draft = (await leg(t, "gauge")).read("draft-api.md");
  assert.match(draft, /^# A draft addition to the kit\n/);
  assert.match(draft, /### A workbench is one file/);
  assert.match(draft, /### If you are writing a package, not a workbench/);
  assert.match(draft, /\.leave\(<part1>\.out\.<family>\.<part2>\.<input>\)/);
  assert.doesNotMatch(draft, /^>|What to report|Whether you wrote `hits`|stage 2 page|This section is what a blind agent|Questions for Ben|Corrected/m);
});

test("a package's reference gives its ports and frames as the kit prints them, its views, Controls and clock", async (t) => {
  const { read } = await leg(t, "studio");
  const loops = read("refs/loops.md");
  assert.match(loops, /## Written by hand/);
  assert.match(loops, /## Generated from the package/);
  assert.match(loops, /`sends\.<instrument>\.<input>`: Event/);
  assert.match(loops, /`roll`: 2 dims, with an extent/);
  assert.match(loops, /`marks` \("Marks"\), drawn in the frame `roll`/);
  assert.match(read("refs/transport.md"), /Control `tempo`: number, "Tempo", min 40, max 240; it plays the input `tempo`/);
  assert.match(read("refs/transport.md"), /Its clock ticks/);
  assert.match(read("refs/tone.md"), /`note`: `Event<\{ pitch: f64, velocity: f64 = 1 \}>`/);
  assert.match(read("refs/tone.md"), /No views\./);
});

test("the press's packages generate too, and every one of them steps only on demand", async (t) => {
  const { read } = await leg(t, "press");
  for (const p of TASKS.press.packages) assert.match(read(`refs/${p}.md`), /Its clock steps only on demand/, p);
  assert.match(read("refs/layout.md"), /`metrics\.<face>`/);
  assert.match(read("refs/label.md"), /`card`: 2 dims, with an extent/);
});

test("check.sh refuses a bad hand-in, accepts a good one, and logs each run with the files", async (t) => {
  const { dir } = await leg(t, "studio");
  const log = join(dir, "log.jsonl");
  const run = () => spawnSync("/bin/sh", [join(dir, "check.sh")], { encoding: "utf8" });
  writeFileSync(join(dir, "workbench.js"), `import { compose } from "kit/compose";\nexport default () => compose("w");\n`);
  const bad = run();
  assert.equal(bad.status, 1, bad.stderr);
  assert.match(bad.stdout, /^workbench\.js:1: R3: /m);
  writeFileSync(join(dir, "workbench.js"), `import { workbench } from "kit/workbench";\nimport { loops } from "loops";\nexport default () => {\n  const a = loops("a");\n  return workbench("w").part(a).show(a);\n};\n`);
  writeFileSync(join(dir, "REPORT.md"), TASKS.studio.sections.map((s) => `## ${s}\n`).join("\n"));
  const good = run();
  assert.equal(good.status, 0, good.stdout + good.stderr);
  const entries = readFileSync(log, "utf8").trim().split("\n").map((l) => JSON.parse(l));
  assert.equal(entries.length, 2);
  assert.match(entries[0].files["workbench.js"], /compose\("w"\)/);
});
