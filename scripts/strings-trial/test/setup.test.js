// What a leg is given: the task, the rules, the kit's pages, the idioms page and the scaffold, and nothing that builds
// the thing it is asked for (no reference Program, no oracle). check.sh runs end to end.

import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, readdirSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setupLeg } from "../setup.js";
import { DEFAULT_BUDGET } from "../../../kit/ir/index.js";

/** Every file under a folder, relative. @param {string} dir @param {string} [rel] @returns {string[]} */
const files = (dir, rel = "") => readdirSync(join(dir, rel)).flatMap((n) => (statSync(join(dir, rel, n)).isDirectory() ? files(dir, `${rel}${n}/`) : [`${rel}${n}`]));
const HERE = new URL(".", import.meta.url).pathname;

for (const task of /** @type {const} */ (["p", "g"])) {
  test(`task ${task}: a leg's folder holds the task, rules, kit pages, idioms and scaffold, and no solution`, async () => {
    const dir = join(mkdtempSync(join(tmpdir(), "strings-setup-")), "leg");
    await setupLeg(dir, task);
    const all = files(dir);
    for (const f of ["task.md", "rules.md", "check.sh", "hash.sh", "workbench.js", "docs/idioms.md", "docs/kit/START.md", "docs/kit/API.md", "docs/kit/docs/lambdas.md"]) assert.ok(all.includes(f), `${f} is missing`);
    assert.ok(all.some((f) => f.endsWith("/wb-package.json") && !f.startsWith("docs/")), "the scaffold's package is there");
    assert.ok(!all.some((f) => /fixtures|oracle|LEG-PROMPT|\.prerelease\./.test(f)), "no fixture, oracle or prompt");
    // blindness: no line of a reference Program (a long one, so no shared boilerplate) is in anything a leg holds
    const given = all.filter((f) => /\.(js|md|json|sh)$/.test(f)).map((f) => readFileSync(join(dir, f), "utf8")).join("\n");
    const ref = readFileSync(join(HERE, "..", "fixtures", `${task}-ref`, "workbench.js"), "utf8");
    const stub = new Set(readFileSync(join(dir, "workbench.js"), "utf8").split("\n").map((l) => l.trim()));
    const lines = ref.split("\n").map((l) => l.trim()).filter((l) => l.length >= 30 && !l.startsWith("//") && !stub.has(l));
    assert.ok(lines.length > 3);
    for (const l of lines) assert.ok(!given.includes(l), `a line of the reference solution is given to a leg: ${l}`);
    assert.ok(!/<KIT>|<DIR>/.test(readFileSync(join(dir, "task.md"), "utf8") + readFileSync(join(dir, "rules.md"), "utf8")), "the placeholders are filled");
  });
}

test("the idioms page is placeholders: every code block names only <placeholders> and the kit's own words", () => {
  const text = readFileSync(join(HERE, "..", "docs", "idioms.md"), "utf8");
  const blocks = [...text.matchAll(/```js\n([\s\S]*?)```/g)].map((m) => m[1]);
  assert.ok(blocks.length >= 3);
  const KIT = new Set(["const", "let", "for", "if", "return", "function", "length", "push", "pop", "utf16Codes", "fromUtf16Codes", "Math"]);
  for (const b of blocks) {
    const words = b.replace(/\/\/.*$/gm, "").replace(/<[^>]*>/g, "").match(/[A-Za-z_]\w*/g) ?? [];
    for (const w of words) assert.ok(KIT.has(w), `a code block names "${w}", which is neither a placeholder nor the kit's`);
  }
});

test("the idioms page prints the kit's default budgets: steps, call depth and items made", () => {
  const text = readFileSync(join(HERE, "..", "docs", "idioms.md"), "utf8");
  const n = (/** @type {number} */ x) => x.toLocaleString("en-US");
  for (const [what, v] of Object.entries(DEFAULT_BUDGET)) assert.ok(text.includes(n(v)), `the page does not print the ${what} budget, ${n(v)}`);
});

test("check.sh runs the checker on the folder it sits in: the scaffold's stub fails with exit 1, and a bad call exits 2", async () => {
  const dir = join(mkdtempSync(join(tmpdir(), "strings-setup-")), "leg");
  await setupLeg(dir, "g");
  const r = spawnSync("sh", [join(dir, "check.sh")], { encoding: "utf8" });
  assert.equal(r.status, 1, r.stdout + r.stderr);
  assert.match(r.stdout, /ST170/);
  assert.ok(existsSync(join(dir, "log.jsonl")), "the run is logged");
  const bad = spawnSync(process.execPath, [join(HERE, "..", "check.js"), "x", dir], { encoding: "utf8" });
  assert.equal(bad.status, 2);
});
