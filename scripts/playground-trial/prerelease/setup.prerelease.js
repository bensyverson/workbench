// What run.sh lays out for a leg, and what it must not: the leg is blind to the thing it builds. Also that the task and
// the rules say what the checker holds a leg to.

import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, readFileSync, readdirSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, relative } from "node:path";
import { CONTROLS, OUTPUTS, GAPS, REPORT_SECTIONS } from "../checker/spec.js";
import { legWith } from "../test/leg-fixture.js";

const HERE = new URL("../", import.meta.url).pathname;
const REPO = new URL("../../../", import.meta.url).pathname;
const read = (/** @type {string} */ p) => readFileSync(p, "utf8");

/** A fresh leg folder, set up by run.sh with no agent. @returns {string} */
function setUp() {
  const parent = mkdtempSync(join(tmpdir(), "playground-setup-"));
  const dir = join(parent, "leg");
  const r = spawnSync("sh", [join(HERE, "run.sh"), dir, "sonnet"], { env: { ...process.env, PLAYGROUND_SETUP_ONLY: "1" }, encoding: "utf8" });
  assert.equal(r.status, 0, r.stderr);
  return dir;
}

/** @param {string} dir @returns {string[]} every file under it, relative */
function filesUnder(dir) {
  /** @type {string[]} */
  const out = [];
  /** @param {string} d */
  const walk = (d) => { for (const e of readdirSync(d)) { const p = join(d, e); if (statSync(p).isDirectory()) walk(p); else out.push(relative(dir, p)); } };
  walk(dir);
  return out.sort();
}

test("a leg's folder holds the task, the rules, the kit's docs and two scripts", () => {
  const files = filesUnder(setUp());
  for (const f of ["task.md", "rules.md", "check.sh", "hash.sh", "docs/kit/START.md", "docs/kit/API.md", "docs/kit/lower/README.md", "docs/kit/workbench/README.md", "docs/kit/define/README.md"]) assert.ok(files.includes(f), `${f} is not in ${files.join(", ")}`);
});

test("a leg is blind: no example, fixture, reference leg or checker file, and no code but the kit's codes table", () => {
  const dir = setUp();
  const files = filesUnder(dir);
  assert.deepEqual(files.filter((f) => /\.js$/.test(f)), ["docs/kit/define/codes.js"]);
  assert.deepEqual(files.filter((f) => /(^|\/)(examples|fixtures|checker|test)\//.test(f)), []);
  // what only the reference leg and the checker's data say, and the words of a worked example of the thing built:
  // the kit's pages a leg reads hold none of them
  const docs = files.filter((f) => f.startsWith("docs/")).map((f) => read(join(dir, f))).join("\n");
  for (const marker of ["parseGrammar", "packrat", "reference-leg", "calcDialect", "PATHOLOGICAL", "BAD_GRAMMARS", "a list of w", "GAP-", "calculator", "expression language"]) assert.ok(!docs.includes(marker), `${marker} is in the docs a leg reads`);
  const rest = files.filter((f) => !f.startsWith("docs/")).map((f) => read(join(dir, f))).join("\n");
  for (const marker of ["parseGrammar", "packrat", "reference-leg", "calcDialect", "BAD_GRAMMARS", "a list of w"]) assert.ok(!rest.includes(marker), `${marker} is in a leg's folder`);
});

test("the docs a leg gets are what the kit's start pages link, and every link they hold resolves or leaves docs/", () => {
  const dir = setUp();
  for (const entry of ["docs/kit/START.md", "docs/kit/API.md"]) {
    const text = read(join(dir, entry));
    for (const m of text.matchAll(/\]\(([^)#\s]+)/g)) {
      const target = m[1];
      if (/^[a-z]+:/.test(target) || target.startsWith("<")) continue;
      const path = join(dir, entry, "..", target);
      if (!path.startsWith(join(dir, "docs"))) continue;
      assert.ok(existsSync(path), `${entry} links ${target}, which is not in the leg's docs`);
    }
  }
});

test("task.md quotes Ben's playground sketch word for word, and holds no code", () => {
  const sketches = read(join(REPO, "project/2026-11-27-workbench-sketches.md"));
  const section = sketches.slice(sketches.indexOf("### Language Design Playground"));
  const lines = section.split("\n").filter((l) => l.trim() !== "");
  const task = read(join(HERE, "docs/task.md"));
  for (const line of lines) assert.ok(task.includes(`> ${line}`) || task.includes(`>${line.startsWith(">") ? "" : " "}${line}`), `the sketch's line is not quoted: ${line}`);
  assert.ok(!/```/.test(task) && !/```/.test(read(join(HERE, "docs/rules.md"))), "the task or the rules hold a code block: a worked example");
});

test("the task names no founding example, and no control set or frame as a floor", () => {
  const text = read(join(HERE, "docs/task.md")) + read(join(HERE, "docs/rules.md"));
  assert.ok(!/DMG|gamepad|joypad|fields shader|\bat least (the|a) (DMG|d-pad|dpad)/i.test(text));
  assert.ok(!/\b(160|144)\s*[x×]\s*(144|160)\b/.test(text));
});

test("the task states every name the checker reads, every gap and every report section", () => {
  const task = read(join(HERE, "docs/task.md"));
  const rules = read(join(HERE, "docs/rules.md"));
  for (const name of [...Object.values(CONTROLS), ...Object.keys(OUTPUTS)]) assert.ok(task.includes(`\`${name}\``), `task.md does not name ${name}`);
  for (const g of GAPS) assert.ok(task.includes(g.id), `task.md does not state ${g.id}`);
  REPORT_SECTIONS.forEach((title, i) => assert.ok(rules.includes(`${i + 1}. **${title}**`), `rules.md does not list report section ${i + 1}, ${title}`));
  assert.match(task, /graded as the code is/, "task.md must say the Bench account is part of the deliverable");
});

test("run.sh refuses a relative directory and one inside the repository", () => {
  const sh = join(HERE, "run.sh");
  const env = { ...process.env, PLAYGROUND_SETUP_ONLY: "1" };
  assert.equal(spawnSync("sh", [sh, "relative/dir", "sonnet"], { env }).status, 2);
  assert.equal(spawnSync("sh", [sh, join(REPO, "scripts/playground-trial-leg-never"), "sonnet"], { env }).status, 2);
  assert.equal(spawnSync("sh", [sh, "/tmp/x"], { env }).status, 2);
});

test("check.sh in a set-up folder checks a leg dropped into it: the reference passes and exits 0", async () => {
  const dir = setUp();
  const leg = await legWith();
  cpSync(join(leg, "calc"), join(dir, "calc"), { recursive: true });
  cpSync(join(leg, "workbench.js"), join(dir, "workbench.js"));
  cpSync(join(leg, "REPORT.md"), join(dir, "REPORT.md"));
  const out = execFileSync("sh", [join(dir, "check.sh")], { encoding: "utf8", env: { ...process.env, PLAYGROUND_PATHOLOGICAL_MS: "3000" } });
  assert.match(out, /no violations/);
  assert.match(out, /kit gap \(reported\): GAP-source-view/);
  assert.ok(existsSync(join(dir, "log.jsonl")), "the run was logged");
});
