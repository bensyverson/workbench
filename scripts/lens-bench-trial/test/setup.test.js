// The folder run.sh gives a leg: the task, the rules, the prescriptions, the kit's documentation laid out as in the
// repository, and the tools. A leg is blind: its folder holds no worked example of what it builds, and its task and
// rules hold no line of kit code. Also the task's quote of the sketch, word for word, and the README's table of codes.
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { execFileSync, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { CODES } from "../checker/codes.js";

const here = (/** @type {string} */ p) => fileURLToPath(new URL(p, import.meta.url));
const REPO = here("../../..");
const RUN = here("../run.sh");
const env = { ...process.env, LENS_SETUP_ONLY: "1" };

/** A leg folder set up by run.sh with no agent started; `use` gets its path. @param {(dir: string) => void} use */
function setUp(use) {
  const base = mkdtempSync(join(tmpdir(), "lens-bench-run-"));
  const dir = join(base, "leg");
  try {
    const out = execFileSync("sh", [RUN, dir, "none"], { env, encoding: "utf8" });
    assert.match(out, /leg\n$/);
    assert.ok(!existsSync(join(dir, "transcript.jsonl")), "no agent was started");
    use(dir);
  } finally { rmSync(base, { recursive: true, force: true }); }
}
/** Every file under a folder, by its path from it. @param {string} dir @returns {string[]} */
const filesUnder = (dir) => /** @type {string[]} */ (readdirSync(dir, { recursive: true })).filter((f) => statSync(join(dir, f)).isFile());
/** The relative links of a Markdown text, without their anchors. @param {string} text */
const linksOf = (text) => [...text.matchAll(/\]\(([^)#\s]+)(?:#[^)]*)?\)/g)].map((m) => m[1]).filter((l) => !/^[a-z]+:/.test(l) && !l.includes("<"));

test("a leg's folder: task, rules, prescriptions, the kit's documentation, three tools and a check.sh that logs", () => {
  setUp((dir) => {
    assert.equal(readFileSync(join(dir, "task.md"), "utf8"), readFileSync(here("../docs/task.md"), "utf8"));
    assert.equal(readFileSync(join(dir, "rules.md"), "utf8"), readFileSync(here("../docs/rules.md"), "utf8"));
    for (const f of ["hash.sh", "wb.sh", "prescriptions/double-gauss.json", "prescriptions/sonnar.json", "prescriptions/glasses.json", "docs/kit/START.md", "docs/kit/API.md", "docs/kit/workbench/README.md", "docs/kit/view/README.md", "docs/kit/panel/README.md", "docs/kit/page/host/README.md"]) assert.ok(existsSync(join(dir, f)), f);
    const check = spawnSync("sh", [join(dir, "check.sh")], { encoding: "utf8" });
    assert.equal(check.status, 1, check.stdout + check.stderr);
    assert.match(check.stdout, /T200/);
    assert.equal(JSON.parse(readFileSync(join(dir, "log.jsonl"), "utf8").trim()).ok, false);
  });
});

test("run.sh refuses an existing folder and a relative path, and makes nothing", () => {
  const base = mkdtempSync(join(tmpdir(), "lens-bench-run-"));
  try {
    assert.equal(spawnSync("sh", [RUN, base, "none"], { env }).status, 2);
    assert.equal(spawnSync("sh", [RUN, "leg", "none"], { env }).status, 2);
    assert.equal(spawnSync("sh", [RUN, join(base, "a")], { env }).status, 2);
    assert.ok(!existsSync(join(base, "a")));
  } finally { rmSync(base, { recursive: true, force: true }); }
});

test("every page the kit's documents link for an author is in the leg's docs, but the view contract draft", () => {
  const NOT_GIVEN = new Set(["project/2026-11-29-view-contract-draft.md", "project/2026-11-29-workbench-dialect-draft.md"]);
  setUp((dir) => {
    for (const doc of ["START.md", "API.md", "workbench/README.md"]) {
      const from = join(REPO, "kit", dirname(doc));
      for (const link of linksOf(readFileSync(join(REPO, "kit", doc), "utf8"))) {
        const target = resolve(from, link);
        if (!existsSync(target) || !statSync(target).isFile() || !/\.(md|js)$/.test(target)) continue;
        const inRepo = target.slice(REPO.length + 1);
        if (inRepo.startsWith("kit/") && /\.md$|codes\.js$/.test(inRepo)) assert.ok(existsSync(join(dir, "docs", inRepo)), `${doc} links ${link}, which the leg's docs lack`);
        else if (inRepo.startsWith("project/")) assert.ok(NOT_GIVEN.has(inRepo), `${doc} links ${inRepo}: give it or name it in NOT_GIVEN`);
      }
    }
  });
});

test("a leg is blind: no worked lens, chart or data-file read in its folder, and no kit code in its task and rules", () => {
  /** @type {string[]} */
  const worked = [];
  for (const root of ["examples/lens", "scripts/lens-bench-trial/fixtures", "scripts/lens-trial/fixtures", "scripts/camera-trial/lens"]) {
    if (existsSync(join(REPO, root))) for (const f of filesUnder(join(REPO, root))) if (/\.(js|json)$/.test(f)) worked.push(readFileSync(join(REPO, root, f), "utf8"));
  }
  assert.ok(worked.length > 20, "the worked files were found");
  setUp((dir) => {
    for (const f of filesUnder(join(dir, "docs"))) {
      const text = readFileSync(join(dir, "docs", f), "utf8");
      assert.doesNotMatch(text, /sonnar|gauss/i, `docs/${f} names a prescription`);
      for (const w of worked) assert.ok(w.length < 200 || !text.includes(w), `docs/${f} holds a worked file`);
    }
    for (const f of ["task.md", "rules.md"]) assert.doesNotMatch(readFileSync(join(dir, f), "utf8"), /```/, `${f} holds a code block`);
    const given = filesUnder(dir).filter((f) => !f.startsWith("docs/") && !f.startsWith("prescriptions/"));
    assert.deepEqual(given.sort(), ["check.sh", "hash.sh", "rules.md", "task.md", "wb.sh"]);
  });
});

test("the task quotes the sketch's Lens Bench section word for word", () => {
  const sketches = readFileSync(join(REPO, "project/2026-11-27-workbench-sketches.md"), "utf8");
  const start = sketches.indexOf("### Lens Bench");
  const section = sketches.slice(start, sketches.indexOf("### Combination Workbench 1"));
  const task = readFileSync(here("../docs/task.md"), "utf8");
  const lines = section.split("\n").filter((l) => l.trim() !== "");
  assert.ok(lines.length >= 8, "the section was found");
  for (const line of lines) assert.ok(task.includes(`> ${line}`), `the task lacks the sketch's line: ${line}`);
});

test("the task names the checks the rules and the checker make: sensor, the data file, the chart, the dock", () => {
  const task = readFileSync(here("../docs/task.md"), "utf8");
  for (const word of ["`sensor`", "JSON data file", "x/y chart", "tabs", "split", "Controls panel", "optimizer is a stretch goal"]) assert.ok(task.includes(word), word);
});

test("the README lists every code the checker has, and no other T2xx", () => {
  const readme = readFileSync(here("../README.md"), "utf8");
  const listed = [...readme.matchAll(/^\| (T2\d\d) \|/gm)].map((m) => m[1]);
  assert.deepEqual(listed, Object.keys(CODES));
});
