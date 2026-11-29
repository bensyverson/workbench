// The Lens Bench trial's checker in view mode (leaf twJXv2, for the view contract's dogfood): the picture is a declared
// web view, not a Draw stage. On the view-mode reference leg (fixtures/view-leg: the reference package with one view
// and no Draw output) and copies of it with one thing broken each; on the Draw reference leg and the 2026-11-29
// records, which a view leg's checker refuses with a fix and the original mode still passes.
import { test } from "node:test";
import assert from "node:assert/strict";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { checkLeg, MODES } from "../checker/leg.js";
import { main, EXIT } from "../check.js";

const at = (/** @type {string} */ p) => fileURLToPath(new URL(p, import.meta.url));
const VIEW_LEG = at("../fixtures/view-leg");
const DRAW_LEG = at("../fixtures/leg");
const RUNS = ["../runs/2026-11-29-sonnet", "../runs/2026-11-29-haiku"].map(at);
const HASH = at("../../pkg/hash.js");

/** A copy of the view reference leg with `edit` applied to its files, rehashed. @param {(dir: string) => void} edit */
function broken(edit) {
  const dir = mkdtempSync(join(tmpdir(), "lens-trial-view-"));
  cpSync(VIEW_LEG, dir, { recursive: true });
  edit(dir);
  execFileSync(process.execPath, [HASH, join(dir, "optic")]);
  return dir;
}
/** @param {string} dir @param {string} file @param {string} from @param {string} to */
function replace(dir, file, from, to) {
  const p = join(dir, file);
  const text = readFileSync(p, "utf8");
  assert.ok(text.includes(from), `${file} holds ${from}`);
  writeFileSync(p, text.replace(from, to));
}
/** The error diagnostics of a view-mode check; a copy is removed afterward. @param {string} dir @param {"draw" | "view"} [mode] */
async function errors(dir, mode = "view") {
  const kept = [VIEW_LEG, DRAW_LEG, ...RUNS].includes(dir);
  try { return (await checkLeg(dir, { mode })).diagnostics.filter((d) => d.severity === "error"); } finally { if (!kept) rmSync(dir, { recursive: true, force: true }); }
}
/** @param {string} dir @param {"draw" | "view"} [mode] */
const codes = async (dir, mode = "view") => (await errors(dir, mode)).map((d) => d.code);

test("the modes are draw (the original, the default), view, and render (added by leaf X7ckxu: test/render.test.js)", () => {
  assert.deepEqual(MODES, ["draw", "view", "render"]);
});

test("the view reference leg checks clean in view mode: a view of each example is placed, a Grip's drag through wb-grip changes the EFL, both Controls change what the view is handed, the glue places a view", async () => {
  const r = await checkLeg(VIEW_LEG, { mode: "view" });
  assert.deepEqual(r.diagnostics.filter((d) => d.severity === "error"), []);
  assert.equal(r.measured.mode, "view");
  const dg = /** @type {any} */ (r.measured["examples/double-gauss.js"]);
  assert.ok(Math.abs(dg.efl - 99.913) < 0.001, String(dg.efl));
  assert.deepEqual(dg.views, ["section"]);
  assert.equal(dg.grips.length, 11);
  assert.equal(dg.drag.changed, true);
  assert.match(dg.drag.to, /^arg\.double-gauss\.surface#\d+:0\.radius$/);
  assert.notEqual(dg.drag.efl[0], dg.drag.efl[1]);
  assert.deepEqual(dg.controls.map((/** @type {any} */ c) => [c.name, c.changed]), [["field", true], ["aperture", true]]);
  assert.deepEqual(/** @type {any} */ (r.measured.glue).views, ["sonnar.section"]);
  assert.ok(r.notes.some((n) => /1 view placed \(section\)/.test(n)), r.notes.join("\n"));
});

test("T114: a Draw-stage hand-in fails in view mode with a fix that names the declared view, and passes in the original mode", async () => {
  const found = await errors(DRAW_LEG);
  const t114 = found.filter((d) => d.code === "T114");
  assert.equal(t114.length, 2, found.map((d) => `${d.code} ${d.message}`).join("\n"));
  assert.match(t114[0].message, /stage/);
  assert.equal(t114[0].file, "optic/optic.ui.js");
  assert.match(t114[0].fix, /views/);
  assert.match(t114[0].fix, /docs\/kit\/API\.md/);
  assert.match(t114[1].message, /Draw output 'view'/);
  assert.equal(t114[1].file, "optic/optic.dialect.js");
  assert.deepEqual(await codes(DRAW_LEG, "draw"), []);
});

test("the 2026-11-29 records still pass in the original mode, and each fails in view mode with T114", async () => {
  for (const run of RUNS) {
    assert.deepEqual(await codes(run, "draw"), [], run);
    const bare = await checkLeg(run);
    assert.equal(bare.measured.mode, "draw", "no mode given is the original mode");
    assert.deepEqual(bare.diagnostics.filter((d) => d.severity === "error"), []);
    assert.ok((await codes(run, "view")).includes("T114"), run);
  }
});

test("the view reference leg is not a Draw leg: the original mode finds no picture in it", async () => {
  assert.ok((await codes(VIEW_LEG, "draw")).includes("T105"));
});

test("T114: a view leg that also keeps a Draw output", async () => {
  const c = await codes(broken((d) => replace(d, "optic/optic.dialect.js", '      bfl: { seam: "f64", from: "bfl", note: "back focal length, mm" },\n', '      bfl: { seam: "f64", from: "bfl", note: "back focal length, mm" },\n      picture: { seam: "Draw<8>@mm", note: "a line", layers: [{ from: () => [{ op: "line", points: [[0, 0], [1, 1]], width: 1, stroke: "#ffffff" }] }] },\n')));
  assert.deepEqual(c, ["T114"]);
});

test("T115: no view declared, so nothing of the lens is placed (T105) and the glue places none (T113)", async () => {
  const c = await codes(broken((d) => {
    replace(d, "optic/optic.ui.js", '  views: {\n    section: { element: "optic-section", module: "./optic-section.js", label: "Section", frame: "mm", reads: { surfaces: (s) => s.surfaces.length } },\n  },\n', "");
    replace(d, "optic/optic.ui.js", '  grips: {\n    radius: { each: "surfaces", kind: "length", at: (sf) => [sf.z, -sf.semi], axis: () => [1, 0], to: (sf) => sf.radius, label: "radius" },\n  },\n', "");
    replace(d, "optic/wb-package.json", '  "modules": [\n    "optic-section.js"\n  ],\n', "");
    rmSync(join(d, "optic/optic-section.js"));
  }));
  for (const code of ["T115", "T105", "T113", "T106"]) assert.ok(c.includes(code), `${code} in ${c.join(" ")}`);
});

test("T106 and T107: a view with no Grip", async () => {
  const c = await codes(broken((d) => replace(d, "optic/optic.ui.js", '    radius: { each: "surfaces", kind: "length", at: (sf) => [sf.z, -sf.semi], axis: () => [1, 0], to: (sf) => sf.radius, label: "radius" },\n', "")));
  assert.ok(c.includes("T106") && c.includes("T107"), c.join(" "));
});

test("T108: a Grip whose drag changes neither the EFL nor what the view is handed", async () => {
  const c = await codes(broken((d) => {
    replace(d, "optic/optic.runtime.js", "radius: `arg.${record.name}.surface#${i}:0.radius`", "radius: `arg.${record.name}.surface#${i}:0.semi`");
    replace(d, "optic/optic.runtime.js", "const sf = { z, semi: c.semi,", "const sf = { z, semi: 20,");
  }));
  assert.ok(c.includes("T108"), c.join(" "));
});

test("T109 and T110: one Control, which is not enough for the field and the aperture", async () => {
  const c = await codes(broken((d) => replace(d, "optic/optic.ui.js", '    aperture: { kind: "number", label: "f-number", min: 1, max: 16, value: 2 },\n', "")));
  assert.ok(c.includes("T109") && c.includes("T110"), c.join(" "));
});

/** The reference with a state that changes by itself: an `age` every step adds to (found in review, leaf CGrcbD). @param {string} d @param {string} step  the step's last line */
function aging(d, step) {
  replace(d, "optic/optic.dialect.js", 'efl: "f64", bfl: "f64",', 'age: "f64", efl: "f64", bfl: "f64",');
  replace(d, "optic/optic.runtime.js", "init: (record) => traced(record, 10, 2),", "init: (record) => ({ ...traced(record, 10, 2), age: 0 }),");
  replace(d, "optic/optic.runtime.js", "    return field === s.field && fnum === s.fnum ? s : traced(record, field, fnum);", step);
}

test("a state that changes by itself is not a Control's doing: dead Controls are T110 on a lens that ages", async () => {
  // what a view is handed holds the whole state, so "it changed" must be against a page nobody played, not against a second earlier
  const deaf = await codes(broken((d) => aging(d, "    return { ...s, age: s.age + 1 };")));
  assert.ok(deaf.includes("T110"), deaf.join(" "));
  // what must still pass: the same aging lens with live Controls and a Grip on the radius
  assert.deepEqual(await codes(broken((d) => aging(d, "    return { ...(field === s.field && fnum === s.fnum ? s : traced(record, field, fnum)), age: s.age + 1 };"))), []);
});

test("T113: a glue that shows nothing places no view", async () => {
  const c = await codes(broken((d) => replace(d, "workbench.js", "    .show(lens);", ";")));
  assert.deepEqual(c, ["T113"]);
});

test("a read that does not lower is listed by the checker, in either mode, at the UI module", async () => {
  const edit = (/** @type {string} */ d) => replace(d, "optic/optic.ui.js", "reads: { surfaces: (s) => s.surfaces.length }", 'reads: { surfaces: (s) => s.surfaces.length, mixed: (s) => (s.efl > 50 ? "long" : s.efl) }');
  const found = await errors(broken(edit));
  const u = found.filter((d) => d.code === "U023");
  // once per example played, and once for the glue
  assert.ok(u.length >= 3, found.map((d) => `${d.code} ${d.message}`).join("\n"));
  assert.match(u[0].message, /views\.section\.reads\.mixed/);
  assert.equal(u[0].file, "optic/optic.ui.js");
  assert.ok((await codes(broken(edit), "draw")).includes("U023"));
});

test("the CLI: --mode view checks a view leg, the mode is logged, and a mode that is neither is a bad invocation", async () => {
  const dir = mkdtempSync(join(tmpdir(), "lens-trial-view-log-"));
  const log = join(dir, "log.jsonl");
  const was = process.env.LENS_TRIAL_LOG;
  process.env.LENS_TRIAL_LOG = log;
  const out = console.log, err = console.error;
  /** @type {string[]} */
  const printed = [];
  console.log = (/** @type {unknown} */ s) => { printed.push(String(s)); }; console.error = () => {};
  try {
    assert.equal(await main(["--mode", "view", VIEW_LEG]), EXIT.ok);
    assert.equal(await main(["--mode", "view", DRAW_LEG]), EXIT.violations);
    assert.equal(await main([DRAW_LEG]), EXIT.ok);
    assert.equal(await main(["--mode", "canvas", VIEW_LEG]), EXIT.usage);
    assert.equal(await main(["--mode", "view"]), EXIT.usage);
    assert.equal(await main(["--mode", "view", "--help"]), EXIT.ok);
  } finally {
    console.log = out; console.error = err;
    if (was === undefined) delete process.env.LENS_TRIAL_LOG; else process.env.LENS_TRIAL_LOG = was;
  }
  const lines = readFileSync(log, "utf8").trim().split("\n").map((l) => JSON.parse(l));
  assert.deepEqual(lines.map((l) => [l.mode, l.ok]), [["view", true], ["view", false], ["draw", true], [null, false], ["view", false], ["view", true]]);
  assert.ok(lines[1].codes.includes("T114"));
  assert.ok(printed.some((p) => /T114 .*\n {2}fix: /.test(p)), "the violation prints with its fix");
  // the view primer speaks of a view, not of a Draw stage
  assert.match(printed.at(-1) ?? "", /declared view/);
  assert.doesNotMatch(printed.at(-1) ?? "", /J… kit\/draw/);
  rmSync(dir, { recursive: true, force: true });
});
