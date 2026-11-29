// The frozen Lens package and the folder a leg starts in: the package loads and plays as the workbench page plays it
// and passes the Lens Bench trial's own checker in view mode (it is that trial's Sonnet hand-in, plus the lens port,
// with a declared web view in place of its Draw stage); its lens output is the published prescription, surface for
// surface; its view is handed the state's geometry and its Grips in the view's frame; and run.sh's folder holds what
// the brief says, with a check.sh that sees the frozen package unedited and asks for the leg's own package, and
// every page kit/API.md sends an author to for views.
import { test } from "node:test";
import assert from "node:assert/strict";
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { execFileSync, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../pkg/dir.js";
import { loadPreset } from "../../../kit/page/host/load.js";
import { ENV, drivenSession } from "../../lens-trial/checker/env.js";
import { checkLeg as checkLensLeg } from "../../lens-trial/checker/leg.js";
import { FROZEN, CHECKS } from "../checker/leg.js";
import { indexAt } from "../checker/trace.js";

const here = (/** @type {string} */ p) => fileURLToPath(new URL(p, import.meta.url));
const readJson = (/** @type {string} */ p) => JSON.parse(readFileSync(here(p), "utf8"));

// Lost its draw-mode half on 2026-11-29 (leaf E2Ro1W): the last two lines ran the Lens Bench checker's original mode
// and expected T105, "it has no Draw stage any more". That mode is frozen (scripts/lens-trial/README.md, top block),
// and it reads the Grips the host drew over its canvas (`session.grips()`), which went with the canvas, so the mode
// no longer runs on the live kit. The view-mode half is unchanged.
test("the frozen Lens package is still a whole Lens Bench, shown by a declared view: the Lens Bench trial's checker passes it in view mode", async () => {
  const dir = mkdtempSync(join(tmpdir(), "camera-trial-frozen-"));
  try {
    cpSync(FROZEN, join(dir, "lensbench"), { recursive: true });
    // the Sonnet hand-in's own glue: it shows the lens part, and a part with views is shown by them
    cpSync(here("../../lens-trial/runs/2026-11-29-sonnet/workbench.js"), join(dir, "workbench.js"));
    const r = await checkLensLeg(dir, { mode: "view" });
    assert.deepEqual(r.diagnostics.filter((d) => d.severity === "error"), []);
    const dg = /** @type {any} */ (r.measured["examples/double-gauss.js"]);
    assert.deepEqual(dg.views, ["section"]);
    assert.equal(dg.drag.changed, true);
    assert.match(dg.drag.to, /^arg\.double-gauss\.surface#\d+:0$/);
    assert.deepEqual(/** @type {any} */ (r.measured.glue).views, ["doublet.section"]);
  } finally { rmSync(dir, { recursive: true, force: true }); }
});

test("the frozen package's view: one declared view in the view frame, no stage and no Draw output, handed the state's geometry and a Grip per curved surface in that frame", async () => {
  const loaded = await loadPreset({ packages: { lensbench: readPackageDir(FROZEN) }, package: "lensbench", example: "examples/double-gauss.js" }, ENV);
  assert.deepEqual(loaded.diagnostics, []);
  const ui = loaded.packages[0].loaded.ui, dialect = loaded.packages[0].loaded.dialect;
  assert.equal(ui.stage, undefined);
  assert.deepEqual(Object.keys(ui.views), ["section"]);
  assert.deepEqual({ element: ui.views.section.element, module: ui.views.section.module, frame: ui.views.section.frame }, { element: "lensbench-section", module: "./lensbench-section.js", frame: "view" });
  assert.deepEqual(Object.values(dialect.seams.out).filter((/** @type {any} */ o) => o.seam?.kind === "draw"), []);
  assert.deepEqual(JSON.parse(readFileSync(join(FROZEN, "wb-package.json"), "utf8")).modules, ["lensbench-section.js"]);
  const { session } = drivenSession(loaded);
  const snap = session.viewSnapshot("double-gauss", "section");
  session.stop();
  assert.deepEqual(snap.frame, { name: "view", extent: { min: [0, 0], max: [1000, 560] } });
  // a Grip per curved surface (the stop is flat), each inside the frame's extent
  assert.equal(snap.grips.length, 10);
  for (const g of snap.grips) assert.ok(g.at[0] >= 0 && g.at[0] <= 1000 && g.at[1] >= 0 && g.at[1] <= 560 && !g.disabled, JSON.stringify(g));
  assert.ok(snap.state.glass.length >= 6 && snap.state.lines.length > 10, "the outlines and rays the element draws are the state's");
  // the element's module draws only what the snapshot holds: it reads no clock, fetches nothing, imports nothing
  const module = readFileSync(join(FROZEN, "lensbench-section.js"), "utf8");
  assert.match(module, /customElements\.define\("lensbench-section"/);
  assert.match(module, /new CustomEvent\("wb-grip"/);
  assert.doesNotMatch(module, /Date\.now|performance\.now|fetch\(|^import /m);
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
    // the glass's Abbe number rides beside its index, so a consumer can find the index at any wavelength; air has none (0)
    const want = { radius: s.radius ?? 0, thickness: s.thickness ?? 0, index: s.glass === "air" ? 1 : glasses[s.glass].nd, abbe: s.glass === "air" ? 0 : glasses[s.glass].vd, stop: s.stop === true };
    assert.deepEqual({ radius: lens[i].radius, thickness: lens[i].thickness, index: lens[i].index, abbe: lens[i].abbe, stop: lens[i].stop }, want, `surface ${i}`);
    assert.deepEqual(Object.keys(lens[i]).sort(), ["abbe", "index", "radius", "semi", "stop", "thickness"]);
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
    for (const f of ["task.md", "rules.md", "checks.json", "check.sh", "hash.sh", "lensbench/wb-package.json", "lensbench/lensbench.dialect.js", "lensbench/lensbench-section.js", "docs/kit/START.md", "docs/kit/API.md", "docs/kit/compose/README.md", "docs/kit/run/README.md", "docs/kit/seam/README.md", "docs/kit/page/host/README.md"]) {
      assert.ok(existsSync(join(dir, f)), f);
    }
    assert.ok(!existsSync(join(dir, "transcript.jsonl")), "no agent was started");
    // every page kit/API.md's Views section sends an author to
    const api = readFileSync(here("../../../kit/API.md"), "utf8");
    const views = api.slice(api.indexOf("### Views"), api.indexOf("\n## ", api.indexOf("### Views")));
    const links = [...views.matchAll(/\]\(([^)#\s]+)(?:#[^)]*)?\)/g)].map((m) => m[1]);
    assert.ok(links.length >= 3, links.join(" "));
    for (const l of links) assert.ok(existsSync(resolve(join(dir, "docs/kit"), l)), `${l}, which kit/API.md's Views section links`);
    // the one worked view a camera leg sees is the frozen package's: the kit's own fixture is not in its folder
    assert.ok(!existsSync(join(dir, "docs/examples")) && !existsSync(join(dir, "examples")));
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
  // wavelengths: the one formula, in words and symbols, with its three lines; the film stays one number per cell
  assert.match(task, /n\(λ\) = A \+ B \/ λ²/);
  assert.match(task, /B = \(nd − 1\) \/ \(vd × \(1 \/ λF² − 1 \/ λC²\)\)/);
  assert.match(task, /A = nd − B \/ λd²/);
  for (const line of ["587.6", "486.1", "656.3"]) assert.ok(task.includes(line), line);
  assert.match(task, /all wavelengths together/);
  // the worked numbers the task prints are the checker's own
  assert.ok(task.includes(indexAt(1.64238, 48, 486.1).toFixed(5)) && task.includes(indexAt(1.64238, 48, 656.3).toFixed(5)), `${indexAt(1.64238, 48, 486.1)} ${indexAt(1.64238, 48, 656.3)}`);
  assert.match(task, /B is 7005\.34 and A is 1\.62209/);
  assert.match(task, /`abbe`/);
  assert.doesNotMatch(task, /Light has one color/);
  assert.doesNotMatch(rules, /no colors of light/);
  assert.match(rules, /No GPU/);
  assert.match(rules, /no stand-in for the lens/);
  assert.ok(CHECKS.notes.some((n) => /wavelength/.test(n) && /nanometers/.test(n)));
  for (const section of ["Difficulty", "What I built", "The glue", "The view", "Where the trace lives", "Where the docs misled me", "What I guessed", "APIs I fought", "Gaps", "What I needed from the Lens package", "Docs I could not reach", "Checker runs"]) assert.ok(rules.includes(`**${section}**`), section);
  assert.match(brief, /^---$/m);
  // no line of kit code in what the leg is handed: the kit's documentation teaches the syntax, with placeholders
  for (const text of [task, rules, brief.slice(brief.indexOf("\n---\n"))]) {
    assert.doesNotMatch(text, /defineUI|defineDialect|defineRuntime|\.wire\(|\.part\(|views:/);
  }
});
