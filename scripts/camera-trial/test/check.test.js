// The camera trial's checker on its reference leg (fixtures/leg: a small camera package, the three check glues and a
// workbench, beside a copy of the frozen Lens package) and on copies of it with one thing wrong each, so the clean leg
// is seen to pass and every trial code is seen to fire.
import { test } from "node:test";
import assert from "node:assert/strict";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { checkLeg, wireProblem, frozenProblems, CheckTargetError, TOLERANCE, CHECKS, FROZEN, allChecks } from "../checker/leg.js";
import { main, EXIT } from "../check.js";

const FIXTURE = fileURLToPath(new URL("../fixtures/leg", import.meta.url));
const HASH = fileURLToPath(new URL("../../pkg/hash.js", import.meta.url));

/** A leg folder: the reference leg beside the frozen Lens package, with `edit` applied and the camera rehashed. @param {(dir: string) => void} [edit] */
function leg(edit = () => {}) {
  const dir = mkdtempSync(join(tmpdir(), "camera-trial-"));
  cpSync(FIXTURE, dir, { recursive: true });
  cpSync(FROZEN, join(dir, "lensbench"), { recursive: true });
  edit(dir);
  execFileSync(process.execPath, [HASH, join(dir, "camera")]);
  return dir;
}
/** @param {string} dir @param {string} file @param {string} from @param {string} to */
function replace(dir, file, from, to) {
  const p = join(dir, file);
  const text = readFileSync(p, "utf8");
  assert.ok(text.includes(from), `${file} holds ${from}`);
  writeFileSync(p, text.replace(from, to));
}
/** A leg's check, its folder removed after. @param {(dir: string) => void} [edit] */
async function checked(edit) {
  const dir = leg(edit);
  try { return await checkLeg(dir); } finally { rmSync(dir, { recursive: true, force: true }); }
}
/** The error codes of a broken leg. @param {(dir: string) => void} edit */
const codes = async (edit) => (await checked(edit)).diagnostics.filter((d) => d.severity === "error").map((d) => d.code);

test("the reference leg checks clean: each check's film is the trace's, the radius edit changes it as the trace says, the workbench plays", async () => {
  const r = await checked();
  assert.deepEqual(r.diagnostics.filter((d) => d.severity === "error"), []);
  assert.equal(r.ok, true);
  const m = /** @type {any} */ (r.measured);
  assert.deepEqual(Object.keys(m.checks), [...CHECKS.checks, ...CHECKS.chromatic.checks].map((c) => c.file));
  for (const c of CHECKS.checks) {
    const got = m.checks[c.file];
    assert.match(got.wire, /^[\w-]+\.out\.lens → [\w-]+\.in\.\w+$/);
    assert.ok(Math.hypot(got.film.x - got.reference.x, got.film.y - got.reference.y) <= TOLERANCE.center, c.file);
    assert.ok(got.film.total > 0 && got.reference.total > 0);
  }
  // the scenes are what the task says they are: a sharp point, a wider one, a disc wider still
  assert.ok(m.checks["checks/sharp.js"].reference.rms < 0.5);
  assert.ok(m.checks["checks/soft.js"].reference.rms > 1.4);
  assert.ok(m.checks["checks/disc.js"].reference.rms > 4);
  const edit = m.checks[CHECKS.edit.check].edit;
  assert.equal(edit.radius, CHECKS.edit.radius);
  assert.equal(edit.changed, true);
  // the edit is one a person would see: the trace's own blur moves by far more than the tolerance
  assert.ok(edit.reference.rms - m.checks[CHECKS.edit.check].reference.rms > 2, JSON.stringify(edit.reference));
  assert.ok(m.workbench.film.total > 0);
  assert.equal(m.frozen, "unedited");
});

test("the tolerances are stated: the center within 0.5 mm, the blur within 20% or 0.4 mm", () => {
  assert.deepEqual(TOLERANCE, { center: 0.5, blur: 0.2, blurFloor: 0.4 });
});

test("T201: the frozen package edited, a file added to it, or a file removed", async () => {
  const edited = await checked((d) => replace(d, "lensbench/trace.js", "let y = 1, nu = 0", "let y = 1.0, nu = 0"));
  assert.deepEqual(edited.diagnostics.map((d) => d.code), ["T201"], "an edited frozen package is not loaded or played");
  assert.match(edited.diagnostics[0].message, /trace\.js/);
  assert.ok((await codes((d) => writeFileSync(join(d, "lensbench/extra.js"), "export const x = 1;\n"))).includes("T201"));
  assert.ok((await codes((d) => rmSync(join(d, "lensbench/refusals/tight.js")))).includes("T201"));
  assert.deepEqual(frozenProblems(FROZEN), []);
});

test("T202: a file of the leg's package is a copy of a frozen package's file", async () => {
  const c = await codes((d) => cpSync(join(d, "lensbench/glasses.js"), join(d, "camera/glasses.js")));
  assert.ok(c.includes("T202"), c.join(" "));
});

test("T200: no frozen package beside the leg's, or two packages of the leg's", async () => {
  assert.ok((await codes((d) => rmSync(join(d, "lensbench"), { recursive: true }))).includes("T200"));
  assert.ok((await codes((d) => cpSync(join(d, "camera"), join(d, "camera2"), { recursive: true }))).includes("T200"));
});

test("T203: a check glue is missing", async () => {
  const c = await codes((d) => rmSync(join(d, "checks/soft.js")));
  assert.deepEqual(c, ["T203"]);
});

test("T204: a check glue with two parts of the leg's package", async () => {
  const c = await codes((d) => {
    replace(d, "checks/disc.js", "  return compose(", "  const cam2 = camera(\"cam2\").film(36, 24, { cols: 48, rows: 32, behind: 66.3 }).light(0, 0, 500, 587.6);\n  return compose(");
    replace(d, "checks/disc.js", ".show(lens)", ".part(cam2).frame(lens.frame.mm, cam2.frame.mm, { scale: 1, offset: 0 }).wire(lens.out.lens, cam2.in.lens).show(lens)");
  });
  assert.deepEqual(c, ["T204"]);
});

test("T205: the lens must reach the camera part on a wire from the lens part's lens output", () => {
  const parts = { lens: "a", camera: "b" };
  assert.equal(wireProblem([{ from: "a.out.lens", to: "b.in.optics" }], parts), null);
  assert.equal(wireProblem([{ from: "page.out.go", to: "b.in.go" }, { from: "a.out.lens", to: "b.in.lens" }], parts), null);
  assert.match(String(wireProblem([], parts)), /no wire/);
  assert.match(String(wireProblem([{ from: "a.out.efl", to: "b.in.focal" }], parts)), /no wire/);
  assert.match(String(wireProblem([{ from: "a.out.lens", to: "c.in.lens" }], parts)), /no wire/);
  assert.match(String(wireProblem([{ from: "a.out.lens", to: "b.param.lens" }], parts)), /no wire/);
});

test("T206: a check whose lens is not the prescribed one (its f-number left at 1.4)", async () => {
  const c = await codes((d) => replace(d, "checks/soft.js", "value: 2.8", "value: 1.4"));
  assert.deepEqual(c, ["T206"]);
});

test("T207: no film output, or one that is not the grid's size", async () => {
  // T215 is the workbench's own film, which the renamed output hides too
  assert.deepEqual([...new Set(await codes((d) => replace(d, "camera/camera.dialect.js", 'film: { seam: "list<f64, 4096>", from: "film"', 'image: { seam: "list<f64, 4096>", from: "film"')))], ["T207", "T215"]);
  const c = await codes((d) => replace(d, "camera/camera.runtime.js", "seen: inputs.$rev.lens })", "seen: inputs.$rev.lens, film: [] })"));
  assert.ok(c.includes("T207") && !c.includes("T209"), c.join(" "));
});

test("T208: a camera whose step never exposes leaves its film empty", async () => {
  const r = await checked((d) => replace(d, "camera/camera.runtime.js", "inputs.$rev.lens === state.seen ? state", "inputs.$rev.lens !== undefined ? state"));
  const first = r.diagnostics.find((d) => d.code === "T208");
  assert.ok(first, r.diagnostics.map((d) => d.code).join(" "));
  assert.match(first.fix, /step/);
});

test("a camera on a demand clock beside the demand lens is exposed: a run of demand parts steps once at 0 (issue EVZck1)", async () => {
  // until 2026-11-29 such a run had no instant before a person's first input, and this was T208's own case
  assert.deepEqual(await codes((d) => replace(d, "camera/camera.runtime.js", "clock: () => ({ tick: 1 / 10 })", "clock: () => ({ demand: true })")), []);
});

test("T209: an image that is not turned over lands on the wrong side of the axis", async () => {
  const c = await codes((d) => replace(d, "camera/expose.js", "(hit[0] + width / 2)", "(-hit[0] + width / 2)"));
  assert.ok(c.includes("T209"), c.join(" "));
});

test("T210: a film 8 mm farther back than the scene says blurs the sharp point, its center still in tolerance", async () => {
  const r = await checked((d) => replace(d, "camera/expose.js", "(vertex + behind - p[2])", "(vertex + behind + 8 - p[2])"));
  const got = r.diagnostics.filter((d) => d.severity === "error").map((d) => `${d.code} ${d.file}`);
  assert.ok(got.includes("T210 checks/sharp.js"), got.join(", "));
  assert.ok(!got.includes("T209 checks/sharp.js"), got.join(", "));
});

test("T211: a camera that exposes its film once does not follow a radius changed in the lens part", async () => {
  const c = await codes((d) => replace(d, "camera/camera.runtime.js", "inputs.$rev.lens === state.seen ? state", "state.seen !== 0 ? state"));
  assert.deepEqual(c, ["T211"]);
});

test("T212: a camera whose film changes with the lens, but not as the changed lens bends light", async () => {
  const c = await codes((d) => replace(d, "camera/camera.runtime.js", "...expose(record, inputs.lens)", "...expose(record, state.seen === 0 ? inputs.lens : inputs.lens.map((s) => ({ ...s, index: 1 + (s.index - 1) * 0.9 })))"));
  assert.deepEqual(c, ["T212"]);
});

test("T213, T214 and T215: no workbench.js, one with no camera part, and one whose film stays dark", async () => {
  assert.deepEqual(await codes((d) => rmSync(join(d, "workbench.js"))), ["T213"]);
  const alone = await codes((d) => writeFileSync(join(d, "workbench.js"), [
    'import { compose } from "kit/compose";',
    'import { lensbench } from "lensbench";',
    "export default () => {",
    '  const lens = lensbench("doublet").param("field", { value: 5, min: 0, max: 25 }).param("fnumber", { value: 5.6, min: 1, max: 22 }).image(36, 24)',
    '    .surface(0, { thickness: 6, semi: 12, stop: true }).surface(62, { thickness: 7, glass: "623569", semi: 18 })',
    '    .surface(-44, { thickness: 3, glass: "673322", semi: 18 }).surface(-125, { semi: 18 });',
    '  return compose("alone").part(lens).show(lens);',
    "};", ""].join("\n")));
  assert.deepEqual(alone, ["T214"]);
  const dark = await codes((d) => {
    replace(d, "workbench.js", ".light(300, 200, 10000, 450)", ".light(90000, 0, 1000, 450)");
    replace(d, "workbench.js", ".light(-900, 100, 6000, 650)", ".light(-90000, 0, 1000, 650)");
    replace(d, "workbench.js", ".disc(-200, -300, 4000, { radius: 250, wavelength: 540 })", ".disc(-90000, 0, 4000, { radius: 250, wavelength: 540 })");
  });
  assert.deepEqual(dark, ["T215"]);
});

test("the kit's own refusals come through: a glue that relates no frames is the composition's error, not a trial code", async () => {
  const c = await codes((d) => replace(d, "checks/sharp.js", "    .frame(lens.frame.mm, cam.frame.mm, { scale: 1, offset: 0 })\n", ""));
  assert.ok(c.length > 0 && c.every((x) => /^S\d+$/.test(x)), c.join(" "));
});

test("the CLI: exit 0 on the reference leg, 1 on a broken one, 2 on a bad invocation, 4 on a missing folder, and one log line each", async () => {
  const dir = mkdtempSync(join(tmpdir(), "camera-trial-log-"));
  const log = join(dir, "log.jsonl");
  const good = leg(), bad = leg((d) => rmSync(join(d, "workbench.js")));
  const was = process.env.CAMERA_TRIAL_LOG;
  process.env.CAMERA_TRIAL_LOG = log;
  const out = console.log, err = console.error;
  /** @type {string[]} */
  const printed = [];
  console.log = (/** @type {any} */ s) => { printed.push(String(s)); }; console.error = () => {};
  try {
    assert.equal(await main([good]), EXIT.ok);
    assert.equal(await main([bad]), EXIT.violations);
    assert.equal(await main([]), EXIT.usage);
    assert.equal(await main([join(dir, "nothing")]), EXIT.target);
  } finally {
    console.log = out; console.error = err;
    if (was === undefined) delete process.env.CAMERA_TRIAL_LOG; else process.env.CAMERA_TRIAL_LOG = was;
    rmSync(good, { recursive: true, force: true }); rmSync(bad, { recursive: true, force: true });
  }
  const lines = readFileSync(log, "utf8").trim().split("\n").map((l) => JSON.parse(l));
  assert.deepEqual(lines.map((l) => l.ok), [true, false, false, false]);
  assert.deepEqual(lines[1].codes, ["T213"]);
  assert.ok(lines[0].measured.checks["checks/sharp.js"].film.total > 0);
  assert.ok(printed.some((p) => /^note: checks\/sharp\.js: /.test(p)), "a note per check says what was measured");
  assert.ok(printed.some((p) => /workbench\.js:1: T213 /.test(p) && /\n {2}fix: /.test(p)));
  rmSync(dir, { recursive: true, force: true });
  await assert.rejects(checkLeg(join(dir, "gone")), CheckTargetError);
});

test("the reference workbench places a view of each package, and the checker says which", async () => {
  const r = await checked();
  assert.deepEqual(/** @type {any} */ (r.measured).workbench.views, ["double-gauss.section", "cam.film"]);
  assert.ok(r.notes.some((n) => /views placed double-gauss\.section, cam\.film/.test(n)), r.notes.join("\n"));
});

test("T216: a workbench that places no view of the camera, or none of the lens", async () => {
  const noCamera = await checked((d) => replace(d, "workbench.js", ".show(split(\"row\", [3, 2], lens.view.section, cam.view.film));", ".show(lens);"));
  const t216 = noCamera.diagnostics.filter((d) => d.code === "T216");
  assert.equal(t216.length, 1, noCamera.diagnostics.map((d) => `${d.code} ${d.message}`).join("\n"));
  assert.match(t216[0].message, /no view of the camera part cam/);
  assert.match(t216[0].fix, /docs\/kit\/compose\/README\.md/);
  const noLens = await codes((d) => replace(d, "workbench.js", ".show(split(\"row\", [3, 2], lens.view.section, cam.view.film));", ".show(split(\"row\", [1, 1], cam.view.film, \"controls\"));"));
  assert.deepEqual(noLens, ["T216"]);
  const none = await checked((d) => replace(d, "workbench.js", "\n    .show(split(\"row\", [3, 2], lens.view.section, cam.view.film));", ";"));
  assert.equal(none.diagnostics.filter((d) => d.code === "T216").length, 2);
});

test("a read of the leg's view that does not lower is listed by the checker, at the leg's UI module", async () => {
  const r = await checked((d) => replace(d, "camera/camera.ui.js", "reads: { lit: (s) => s.reached > 0 }", "reads: { lit: (s) => s.reached > 0, mixed: (s) => (s.reached > 0 ? \"lit\" : s.reached) }"));
  const u = r.diagnostics.filter((d) => d.code === "U023");
  // once for each check glue and once for the workbench
  assert.equal(u.length, allChecks().length + 1, r.diagnostics.map((d) => `${d.code} ${d.message}`).join("\n"));
  assert.match(u[0].message, /views\.film\.reads\.mixed/);
  assert.equal(u[0].file, "camera/camera.ui.js");
  assert.equal(r.ok, false);
});

// ---- wavelengths (leaf twJXv2, part 4) ----

test("every check's source has a wavelength, the three scenes at the d line, and the chromatic pair is one point at a blue and a red wavelength through an uncorrected lens", () => {
  for (const c of CHECKS.checks) assert.equal(c.source.wavelength, 587.6, c.file);
  const [blue, red] = CHECKS.chromatic.checks;
  assert.deepEqual([blue.file, red.file], ["checks/blue.js", "checks/red.js"]);
  assert.ok(blue.source.wavelength < 500 && red.source.wavelength > 600);
  const { wavelength: _b, ...b } = blue.source, { wavelength: _r, ...r } = red.source;
  assert.deepEqual(b, r, "the same source but for its wavelength");
  assert.equal(CHECKS.chromatic.lens.surfaces.filter((s) => s.glass !== undefined).length, 1, "one glass: nothing corrects its color");
  assert.deepEqual(allChecks().map((c) => [c.file, c.lens === CHECKS.chromatic.lens, c.film.behind]), [["checks/sharp.js", false, 66.3], ["checks/soft.js", false, 66.3], ["checks/disc.js", false, 66.3], ["checks/blue.js", true, CHECKS.chromatic.film.behind], ["checks/red.js", true, CHECKS.chromatic.film.behind]]);
});

test("the checker's own trace tells the blue film from the red by more than the tolerance, and the reference camera follows it", async () => {
  const r = await checked();
  const m = /** @type {any} */ (r.measured).checks;
  const blue = m["checks/blue.js"], red = m["checks/red.js"];
  assert.equal(blue.wavelength, CHECKS.chromatic.checks[0].source.wavelength);
  const allowed = (/** @type {number} */ rms) => Math.max(TOLERANCE.blurFloor, TOLERANCE.blur * rms);
  // the two tolerance bands do not meet: no one film passes both
  assert.ok(blue.reference.rms - allowed(blue.reference.rms) > red.reference.rms + allowed(red.reference.rms), `${blue.reference.rms} vs ${red.reference.rms}`);
  assert.ok(Math.abs(blue.reference.rms - 2.63) < 0.02 && Math.abs(red.reference.rms - 1.34) < 0.02, `${blue.reference.rms} ${red.reference.rms}`);
  assert.ok(Math.abs(blue.film.rms - blue.reference.rms) < 0.15 && Math.abs(red.film.rms - red.reference.rms) < 0.15, `${blue.film.rms} ${red.film.rms}`);
  assert.deepEqual(/** @type {any} */ (r.measured).chromatic, { blue: "checks/blue.js", red: "checks/red.js", same: false });
  assert.ok(r.notes.some((n) => /checks\/blue\.js: .*at 430 nm/.test(n)), r.notes.join("\n"));
});

test("T217: a camera that ignores wavelength gives the blue light and the red light one film", async () => {
  const r = await checked((d) => replace(d, "camera/expose.js", "indexAt(s.index, s.abbe, nm)", "s.index"));
  const found = r.diagnostics.filter((d) => d.severity === "error");
  const t217 = found.filter((d) => d.code === "T217");
  assert.equal(t217.length, 1, found.map((d) => `${d.code} ${d.message}`).join("\n"));
  assert.match(t217[0].message, /value for value/);
  assert.match(t217[0].fix, /task\.md, "Wavelengths"/);
  // the blue film is then also not the trace's; the three d-line scenes still pass
  assert.deepEqual(found.map((d) => `${d.code} ${d.file}`).sort(), ["T210 checks/blue.js", "T217 checks/red.js"]);
});

test("a camera whose index at a wavelength is not the task's formula's (the dispersion doubled) fails the blue check", async () => {
  const c = await codes((d) => replace(d, "camera/expose.js", "const B = (nd - 1) / (vd * ", "const B = 2 * (nd - 1) / (vd * "));
  assert.ok(c.includes("T210") && !c.includes("T217"), c.join(" "));
});

test("T206: a chromatic check whose lens is not the one checks.json gives for the pair", async () => {
  const r = await checked((d) => replace(d, "checks/blue.js", "value: 1.6, min: 1", "value: 2.8, min: 1"));
  const t206 = r.diagnostics.filter((d) => d.code === "T206");
  assert.equal(t206.length, 1);
  assert.equal(t206[0].file, "checks/blue.js");
  assert.match(t206[0].fix, /chromatic/);
});
