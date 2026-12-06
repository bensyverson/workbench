// What run.sh lays out for a leg, and what it must not: the leg is blind to the reference and the checker.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative } from "node:path";
import { TASK } from "../checker/leg.js";
import { TASKS, REPORT_SECTIONS } from "../checker/spec.js";
import { ORIGINALS } from "../setup.js";

const HERE = new URL("../", import.meta.url).pathname;

/** A fresh leg folder, set up by run.sh with no agent. @param {string} task */
function setUp(task) {
  const dir = join(mkdtempSync(join(tmpdir(), "bench-port-setup-")), "leg");
  const r = spawnSync("sh", [join(HERE, "run.sh"), task, dir, "sonnet"], { env: { ...process.env, BENCH_PORT_SETUP_ONLY: "1" }, encoding: "utf8" });
  assert.equal(r.status, 0, r.stderr);
  return dir;
}

/** @param {string} dir @returns {string[]} */
const filesUnder = (dir) => readdirSync(dir, { recursive: true }).map(String).filter((f) => statSync(join(dir, f)).isFile()).sort();

for (const task of TASKS) {
  test(`${task}: a leg holds the task, the rules, the signatures, the original and the docs, and nothing that does the work`, () => {
    const dir = setUp(task);
    const files = filesUnder(dir);
    for (const f of ["task.md", "rules.md", "signatures.js", "check.sh", "docs/kit/START.md", "docs/kit/API.md", "docs/kit/docs/lambdas.md", "docs/kit/lower/README.md"]) assert.ok(files.includes(f), `${f} is not in ${files.join(", ")}`);
    assert.deepEqual(ORIGINALS[task].map(([, to]) => `original/${to}`).filter((f) => !files.includes(f)), []);
    assert.ok(statSync(join(dir, "bench")).isDirectory());
    assert.deepEqual(files.filter((f) => /\.js$/.test(f) && !f.startsWith("original/")), ["docs/kit/define/codes.js", "signatures.js"]);
    assert.deepEqual(files.filter((f) => /(^|\/)(fixtures|checker|tasks|test)\//.test(f)), []);
    const all = files.map((f) => readFileSync(join(dir, f), "utf8")).join("\n");
    for (const marker of ["lens-ref", "grotesk-ref", "const LEFT_OUT", "lowerFlat", "counterClockwise", "reference's", "const ended =", "const lost =", "PIXEL_SCENES", "synth reference", "dropOldest", "PRESETS"]) assert.ok(!all.includes(marker), `${marker} is in a leg's folder`);
    assert.match(readFileSync(join(dir, "signatures.js"), "utf8"), /from "kit\/define"/);
  });

  test(`${task}: the task names every entry, and the rules name every section of the report`, () => {
    const text = readFileSync(join(HERE, "docs", task, "task.md"), "utf8");
    for (const name of Object.keys(TASK[task].entries)) assert.ok(text.includes(`\`${name}\``), `${task}/task.md does not name ${name}`);
    const rules = readFileSync(join(HERE, "docs", "rules.md"), "utf8");
    for (const s of REPORT_SECTIONS) assert.ok(rules.includes(s), `rules.md does not name ${s}`);
  });
}

test("every link the start pages hold resolves in the leg's docs, or leaves them", () => {
  const dir = setUp("scene");
  for (const entry of ["docs/kit/START.md", "docs/kit/API.md", "docs/kit/docs/lambdas.md"]) {
    for (const m of readFileSync(join(dir, entry), "utf8").matchAll(/\]\(([^)#\s]+)/g)) {
      const target = m[1];
      if (/^[a-z]+:/.test(target) || target.startsWith("<")) continue;
      const at = join(dir, dirname(entry), target);
      if (!relative(join(dir, "docs"), at).startsWith("..") && !existsSync(at)) assert.ok(/(\.js|\/)$/.test(target) || target.includes("project/") || target.endsWith("glossary.md"), `${entry} links ${target}, which the leg does not get`);
    }
  }
});

test("check.sh runs from the leg's folder, takes entry names, and logs the run", () => {
  const dir = setUp("lens");
  writeFileSync(join(dir, "bench", "a.js"), "export const sag = (r, y) => (r === 0 ? 0 : r - Math.sign(r) * Math.sqrt(Math.max(0, r * r - y * y)));\n");
  const r = spawnSync(join(dir, "check.sh"), ["sag"], { encoding: "utf8" });
  assert.equal(r.status, 1, r.stderr);
  assert.match(r.stdout, /sag \[first\] {2}PASS[\s\S]*BP180[\s\S]*1 of 1 entries pass/);
  const line = JSON.parse(readFileSync(join(dir, "log.jsonl"), "utf8").trim());
  assert.deepEqual([line.task, line.pass, line.total, line.entries.sag.status], ["lens", 1, 1, "pass"]);
  assert.equal(spawnSync(join(dir, "check.sh"), ["nothing"], { encoding: "utf8" }).status, 2);
});
