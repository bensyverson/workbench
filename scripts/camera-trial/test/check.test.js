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
import { checkLeg, wireProblem, frozenProblems, CheckTargetError, TOLERANCE, CHECKS, FROZEN } from "../checker/leg.js";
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
  assert.deepEqual(Object.keys(m.checks), CHECKS.checks.map((c) => c.file));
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
    replace(d, "checks/disc.js", "  return compose(", "  const cam2 = camera(\"cam2\").film(36, 24, { cols: 48, rows: 32, behind: 66.3 }).light(0, 0, 500);\n  return compose(");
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

test("T208: a camera on a demand clock beside the demand lens never steps, so its film is empty", async () => {
  const r = await checked((d) => replace(d, "camera/camera.runtime.js", "clock: () => ({ tick: 1 / 10 })", "clock: () => ({ demand: true })"));
  const first = r.diagnostics.find((d) => d.code === "T208");
  assert.ok(first, r.diagnostics.map((d) => d.code).join(" "));
  assert.match(first.fix, /clock/);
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
    replace(d, "workbench.js", ".light(300, 200, 10000)", ".light(90000, 0, 1000)");
    replace(d, "workbench.js", ".light(-900, 100, 6000)", ".light(-90000, 0, 1000)");
    replace(d, "workbench.js", ".disc(-200, -300, 4000, { radius: 250 })", ".disc(-90000, 0, 4000, { radius: 250 })");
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
