// The frozen Lens package and the folder a leg starts in: the package loads and plays as the workbench page plays it
// and passes the Lens Bench trial's own checker (it is that trial's Sonnet hand-in, plus the lens port); its lens
// output is the published prescription, surface for surface; and run.sh's folder holds what the brief says, with a
// check.sh that sees the frozen package unedited and asks for the leg's own package.
import { test } from "node:test";
import assert from "node:assert/strict";
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFileSync, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../pkg/dir.js";
import { loadPreset } from "../../../kit/page/host/load.js";
import { ENV, drivenSession } from "../../lens-trial/checker/env.js";
import { checkLeg as checkLensLeg } from "../../lens-trial/checker/leg.js";
import { FROZEN, CHECKS } from "../checker/leg.js";

const here = (/** @type {string} */ p) => fileURLToPath(new URL(p, import.meta.url));
const readJson = (/** @type {string} */ p) => JSON.parse(readFileSync(here(p), "utf8"));

test("the frozen Lens package is still a whole Lens Bench: the Lens Bench trial's checker passes it", async () => {
  const dir = mkdtempSync(join(tmpdir(), "camera-trial-frozen-"));
  try {
    cpSync(FROZEN, join(dir, "lensbench"), { recursive: true });
    cpSync(here("../../lens-trial/runs/2026-11-29-sonnet/workbench.js"), join(dir, "workbench.js"));
    const r = await checkLensLeg(dir);
    assert.deepEqual(r.diagnostics.filter((d) => d.severity === "error"), []);
  } finally { rmSync(dir, { recursive: true, force: true }); }
});

test("its lens output is the published Double Gauss, surface for surface, in millimeters, with the stop's opening the f-number leaves", async () => {
  const loaded = await loadPreset({ packages: { lensbench: readPackageDir(FROZEN) }, package: "lensbench", example: "examples/double-gauss.js" }, ENV);
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity !== "warning"), []);
  const { session } = drivenSession(loaded);
  const lens = session.page.run.output("double-gauss", "lens");
  session.stop();
  const published = readJson("../../lens-trial/data/double-gauss.json"), glasses = readJson("../../lens-trial/data/glasses.json").glasses;
  assert.equal(lens.length, published.surfaces.length);
  published.surfaces.forEach((/** @type {any} */ s, /** @type {number} */ i) => {
    const want = { radius: s.radius ?? 0, thickness: s.thickness ?? 0, index: s.glass === "air" ? 1 : glasses[s.glass].nd, stop: s.stop === true };
    assert.deepEqual({ radius: lens[i].radius, thickness: lens[i].thickness, index: lens[i].index, stop: lens[i].stop }, want, `surface ${i}`);
    if (!want.stop) assert.equal(lens[i].semi, s.semiDiameter, `surface ${i}'s semi`);
  });
  // at the example's f/1.4 the stop is not wide open: its opening is the entrance pupil's radius scaled to the stop
  const stop = lens.find((/** @type {any} */ s) => s.stop);
  assert.ok(stop.semi > 20 && stop.semi < 23.5, String(stop.semi));
});

test("checks.json names an example the frozen package has, and a film of at most 4096 cells", () => {
  assert.ok(existsSync(join(FROZEN, "..", CHECKS.lens.example)), CHECKS.lens.example);
  assert.ok(CHECKS.film.cols * CHECKS.film.rows <= 4096);
  assert.deepEqual(CHECKS.checks.map((c) => c.file), ["checks/sharp.js", "checks/soft.js", "checks/disc.js"]);
});

test("run.sh sets a leg's folder up: the task, the rules, the checks, the frozen package, the kit's docs, and a check.sh that asks for the leg's package", () => {
  const base = mkdtempSync(join(tmpdir(), "camera-trial-run-"));
  const dir = join(base, "leg");
  try {
    const out = execFileSync("sh", [here("../run.sh"), dir, "none"], { env: { ...process.env, CAMERA_SETUP_ONLY: "1" }, encoding: "utf8" });
    assert.match(out, /leg\n$/);
    for (const f of ["task.md", "rules.md", "checks.json", "check.sh", "hash.sh", "lensbench/wb-package.json", "lensbench/lensbench.dialect.js", "docs/kit/START.md", "docs/kit/API.md", "docs/kit/compose/README.md", "docs/kit/run/README.md", "docs/kit/seam/README.md", "docs/kit/page/host/README.md"]) {
      assert.ok(existsSync(join(dir, f)), f);
    }
    assert.ok(!existsSync(join(dir, "transcript.jsonl")), "no agent was started");
    const check = spawnSync("sh", [join(dir, "check.sh")], { encoding: "utf8" });
    assert.equal(check.status, 1, check.stdout + check.stderr);
    assert.match(check.stdout, /T200 the folder holds 0 package folders beside lensbench\//);
    assert.doesNotMatch(check.stdout, /T201/);
    assert.equal(JSON.parse(readFileSync(join(dir, "log.jsonl"), "utf8").trim()).codes[0], "T200");
    // a second run into the same folder is refused, as is a relative path
    assert.equal(spawnSync("sh", [here("../run.sh"), dir, "none"], { env: { ...process.env, CAMERA_SETUP_ONLY: "1" } }).status, 2);
    assert.equal(spawnSync("sh", [here("../run.sh"), "leg", "none"], { env: { ...process.env, CAMERA_SETUP_ONLY: "1" } }).status, 2);
  } finally { rmSync(base, { recursive: true, force: true }); }
});

test("the brief, the task and the rules name what the checker reads, and teach no syntax by example", () => {
  const task = readFileSync(here("../docs/task.md"), "utf8"), rules = readFileSync(here("../docs/rules.md"), "utf8"), brief = readFileSync(here("../brief.md"), "utf8");
  assert.match(task, /value output named `film`/);
  assert.match(task, /`row × cols \+ col`/);
  assert.match(task, /within 0\.5 mm/);
  assert.match(task, /within 20% or 0\.4 mm/);
  for (const section of ["Difficulty", "What I built", "The glue", "The view", "Where the trace lives", "Where the docs misled me", "What I guessed", "APIs I fought", "Gaps", "What I needed from the Lens package", "Docs I could not reach", "Checker runs"]) assert.ok(rules.includes(`**${section}**`), section);
  assert.match(brief, /^---$/m);
  // no line of kit code in what the leg is handed: the kit's documentation teaches the syntax, with placeholders
  for (const text of [task, rules, brief.slice(brief.indexOf("\n---\n"))]) {
    assert.doesNotMatch(text, /defineUI|defineDialect|defineRuntime|\.wire\(|\.part\(|views:/);
  }
});
