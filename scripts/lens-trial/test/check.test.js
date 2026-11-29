// The Lens Bench trial's checker on its reference leg (fixtures/leg: a small package that traces the two prescriptions,
// draws them, and declares a radius Grip and field and aperture Controls, and a glue) and on copies of it with one
// thing broken each, so every trial code is seen to fire and the clean leg is seen to pass.
import { test } from "node:test";
import assert from "node:assert/strict";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { checkLeg, reference, TOLERANCE, CheckTargetError } from "../checker/leg.js";
import { main, EXIT } from "../check.js";

const LEG = fileURLToPath(new URL("../fixtures/leg", import.meta.url));
const HASH = fileURLToPath(new URL("../../pkg/hash.js", import.meta.url));

/** A copy of the reference leg with `edit` applied to its files, rehashed. @param {(dir: string) => void} edit */
function broken(edit) {
  const dir = mkdtempSync(join(tmpdir(), "lens-trial-"));
  cpSync(LEG, dir, { recursive: true });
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
/** The error codes of a check. @param {string} dir */
async function codes(dir) {
  try { return (await checkLeg(dir)).diagnostics.filter((d) => d.severity === "error").map((d) => d.code); } finally { if (dir !== LEG) rmSync(dir, { recursive: true, force: true }); }
}

test("the reference leg checks clean: both examples' efl and bfl are the trace's, a Grip changes the EFL, both Controls change the picture, the glue plays", async () => {
  const r = await checkLeg(LEG);
  assert.deepEqual(r.diagnostics.filter((d) => d.severity === "error"), []);
  const dg = /** @type {any} */ (r.measured["examples/double-gauss.js"]);
  assert.ok(Math.abs(dg.efl - 99.913) < 0.001, String(dg.efl));
  assert.equal(dg.drag.changed, true);
  assert.match(dg.drag.to, /^arg\.double-gauss\.surface#\d+:0\.radius$/);
  assert.deepEqual(dg.controls.map((/** @type {any} */ c) => [c.name, c.changed]), [["field", true], ["aperture", true]]);
  assert.ok(/** @type {any} */ (r.measured.glue).ops > 0);
});

test("the reference values are the trace of the harness's prescriptions, and the tolerance is 0.5% of the EFL", () => {
  assert.equal(TOLERANCE, 0.005);
  assert.ok(Math.abs(reference("double-gauss.json").efl - 99.9135) < 1e-3);
  assert.ok(Math.abs(reference("sonnar.json").bfl - 48.366) < 1e-3);
});

test("T103: a radius mistyped in an example puts its EFL outside the tolerance", async () => {
  assert.ok((await codes(broken((d) => replace(d, "optic/examples/sonnar.js", "radius: 36.2,", "radius: 38.2,")))).includes("T103"));
});

test("T104: a thickness mistyped at the back moves the BFL but not the EFL", async () => {
  // the last air space is not part of the lens: changing it moves nothing, so mistype the last glass's thickness instead
  const c = await codes(broken((d) => replace(d, "optic/examples/double-gauss.js", "thickness: 13.9,", "thickness: 16.9,")));
  assert.ok(c.includes("T104"), c.join(" "));
});

test("T102: no efl output", async () => {
  assert.ok((await codes(broken((d) => replace(d, "optic/optic.dialect.js", 'efl: { seam: "f64", from: "efl"', 'focal: { seam: "f64", from: "efl"')))).includes("T102"));
});

test("T101: a prescribed example missing from the manifest", async () => {
  assert.ok((await codes(broken((d) => replace(d, "optic/wb-package.json", '"examples/sonnar.js"\n', '"examples/double-gauss.js"\n')))).includes("T101"));
});

test("T106 and T107: no Grip", async () => {
  const c = await codes(broken((d) => replace(d, "optic/optic.ui.js", '    radius: { each: "surfaces", kind: "length", at: (sf) => [sf.z, -sf.semi], axis: () => [1, 0], to: (sf) => sf.radius, label: "radius" },\n', "")));
  assert.ok(c.includes("T106") && c.includes("T107"), c.join(" "));
  const renamed = await codes(broken((d) => replace(d, "optic/optic.ui.js", 'radius: { each: "surfaces"', 'edge: { each: "surfaces"')));
  assert.deepEqual(renamed, [], "a Grip by another name still counts");
});

test("T108: a Grip whose target is not a radius that changes the EFL (the semi-diameter)", async () => {
  const c = await codes(broken((d) => {
    replace(d, "optic/optic.runtime.js", "radius: `arg.${record.name}.surface#${i}:0.radius`", "radius: `arg.${record.name}.surface#${i}:0.semi`");
    replace(d, "optic/optic.dialect.js", '{ each: "surfaces", from: (sf) => ({ op: "line", points: [[sf.z, -sf.semi], [sf.z, sf.semi]]', '{ each: "surfaces", from: (sf) => ({ op: "line", points: [[sf.z, -1], [sf.z, 1]]');
  }));
  assert.ok(c.includes("T108"), c.join(" "));
});

test("T109 and T110: one Control, which is not enough for the field and the aperture", async () => {
  const c = await codes(broken((d) => replace(d, "optic/optic.ui.js", '    aperture: { kind: "number", label: "f-number", min: 1, max: 16, value: 2 },\n', "")));
  assert.ok(c.includes("T109") && c.includes("T110"), c.join(" "));
});

test("T111: no workbench.js", async () => {
  assert.ok((await codes(broken((d) => rmSync(join(d, "workbench.js"))))).includes("T111"));
});

test("T100: two package folders", async () => {
  assert.ok((await codes(broken((d) => cpSync(join(d, "optic"), join(d, "optic2"), { recursive: true })))).includes("T100"));
});

test("the CLI: exit 0 on the reference leg, 2 on a bad invocation, 4 on a missing folder, and one log line each", async () => {
  const dir = mkdtempSync(join(tmpdir(), "lens-trial-log-"));
  const log = join(dir, "log.jsonl");
  const was = process.env.LENS_TRIAL_LOG;
  process.env.LENS_TRIAL_LOG = log;
  const out = console.log, err = console.error;
  console.log = () => {}; console.error = () => {};
  try {
    assert.equal(await main([LEG]), EXIT.ok);
    assert.equal(await main([]), EXIT.usage);
    assert.equal(await main([join(dir, "nothing")]), EXIT.target);
  } finally {
    console.log = out; console.error = err;
    if (was === undefined) delete process.env.LENS_TRIAL_LOG; else process.env.LENS_TRIAL_LOG = was;
  }
  const lines = readFileSync(log, "utf8").trim().split("\n").map((l) => JSON.parse(l));
  assert.deepEqual(lines.map((l) => l.ok), [true, false, false]);
  assert.ok(lines[0].measured["examples/sonnar.js"].efl > 99);
  rmSync(dir, { recursive: true, force: true });
  await assert.rejects(checkLeg(join(dir, "gone")), CheckTargetError);
});
