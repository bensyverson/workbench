// The camera trial's leg check. The leg folder holds the frozen Lens package (`lensbench/`, as run.sh copied it), one
// package folder of the leg's own (the scene and camera), the check glues data/checks.json names, and `workbench.js`.
// The frozen package is compared file by file with the harness's copy, and the leg's package for copies of its files.
// Each check glue is loaded and played as the workbench page plays a glue (kit/page/host's loadWorkbench and
// createSession); the lens is read from the lens part's `lens` output, the film from the camera part's `film` output,
// and the film's statistics are compared with this checker's own trace (trace.js) of the scene checks.json describes
// through that lens at the source's wavelength. One check is then played on: a radius in the lens part's Program is changed as a Grip's drag
// changes it (the part rebuilt with the argument overridden, logged as a rebuild), and the film compared again. The
// T2xx codes are the trial's own; every K, S, H, N and LOAD error is the kit's or the host's.

import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { readPackageDir, PackageDirError } from "../../pkg/dir.js";
import { checkExamples, textOf } from "../../../kit/package/index.js";
import { runTests } from "../../../kit/page/index.js";
import { moduleScope } from "../../../kit/define/index.js";
import { loadOnePackage, loadWorkbench } from "../../../kit/page/host/load.js";
import { placedViews } from "../../../kit/page/host/view-feed.js";
import { ENV, drivenSession } from "../../lens-trial/checker/env.js";
import { expose, filmStats, sourcePoints, atWavelength } from "./trace.js";

/** @typedef {{ code: string, severity: "error" | "warning", message: string, fix: string, file: string, line: number }} Diagnostic */
/** @typedef {{ ok: boolean, diagnostics: Diagnostic[], notes: string[], measured: Record<string, unknown> }} CheckResult */
/** @typedef {{ total: number, x: number, y: number, rms: number }} Stats */
/** @typedef {Record<string, Record<string, string | Uint8Array>>} Packages */

/** The leg folder is missing, or a package folder in it cannot be read. */
export class CheckTargetError extends Error {}

/**
 * How close a film must be to the checker's trace: its light's center within `center` mm, and its RMS blur radius
 * within `blur` (a fraction of the trace's) or `blurFloor` mm, whichever is more.
 */
export const TOLERANCE = Object.freeze({ center: 0.5, blur: 0.2, blurFloor: 0.4 });

/**
 * The checks: the lens, the film, each glue's one source, the radius edit, and the chromatic pair with its own lens
 * and film (data/checks.json, which a leg gets).
 * @typedef {{ efl: number, stopSemi: number, fnumber: number, example?: string, surfaces?: Array<{ radius: number, thickness?: number, glass?: string, semi: number, stop?: boolean }> }} CheckLens
 * @typedef {import("./trace.js").FilmGrid & { behind: number }} CheckFilm
 * @typedef {{ file: string, source: import("./trace.js").Source }} Check
 * @type {{ notes: string[], lens: CheckLens & { example: string }, film: CheckFilm, checks: Check[], edit: { check: string, surface: number, radius: number },
 *   chromatic: { lens: CheckLens & { surfaces: NonNullable<CheckLens["surfaces"]> }, film: CheckFilm, checks: [Check, Check] } }}
 */
export const CHECKS = JSON.parse(readFileSync(new URL("../data/checks.json", import.meta.url), "utf8"));

/**
 * Every check glue with the lens and the film it is played with: the three scenes with checks.json's `lens` and
 * `film`, then the chromatic pair (blue, red) with `chromatic`'s own.
 * @returns {Array<Check & { lens: CheckLens, film: CheckFilm, where: string }>}
 */
export function allChecks() {
  return [
    ...CHECKS.checks.map((c) => ({ ...c, lens: CHECKS.lens, film: CHECKS.film, where: `write the lens of ${CHECKS.lens.example}, surface for surface, with its fnumber param's value ${CHECKS.lens.fnumber} (checks.json, "lens")` })),
    ...CHECKS.chromatic.checks.map((c) => ({ ...c, lens: CHECKS.chromatic.lens, film: CHECKS.chromatic.film, where: `write the lens checks.json gives for the pair, surface for surface, with its fnumber param's value ${CHECKS.chromatic.lens.fnumber} (checks.json, "chromatic")` })),
  ];
}

/** The harness's frozen Lens package: what a leg's `lensbench/` must still be. */
export const FROZEN = fileURLToPath(new URL("../lens/lensbench", import.meta.url));

/** The frozen package's name, which is its folder's and its Dialect's. */
const LENS = "lensbench";

/** Frames a second on the checker's page. */
const FPS = 60;

/** @param {string} code @param {string} message @param {string} fix @param {string} file @returns {Diagnostic} */
const t = (code, message, fix, file) => ({ code, severity: "error", message, fix, file, line: 1 });

/**
 * A host diagnostic as the checker prints it: its own file under `prefix` (the package folder; by default the folder
 * of the package the loader says it is about), else `file`.
 * @param {any} d @param {string} file @param {string} [prefix] @returns {Diagnostic}
 */
const fromHost = (d, file, prefix = packagePrefix(d)) => ({ code: d.code, severity: d.severity === "warning" ? "warning" : "error", message: d.message, fix: d.fix ?? "see the code's documentation", file: typeof d.file === "string" && d.file && !d.file.startsWith("data:") ? prefix + d.file : file, line: d.line ?? 1 });

/** The folder of the package a host diagnostic is about (the loader's source `package <label>`: a K code, a view's read that did not lower), as a prefix; none otherwise. @param {any} d */
function packagePrefix(d) { return typeof d.source === "string" && d.source.startsWith("package ") ? `${d.source.slice("package ".length)}/` : ""; }

/** The H and N diagnostics of a session's page and run. @param {any} pg @param {string} file */
const runDiagnostics = (pg, file) => [
  ...pg.diagnostics.map((/** @type {any} */ d) => fromHost({ ...d, fix: d.fix ?? "see kit/page's codes" }, file)),
  ...pg.run.diagnostics.map((/** @type {any} */ d) => fromHost({ ...d, message: `${d.part ? `${d.part}: ` : ""}${d.message} (at T=${d.T})`, fix: d.fix ?? "see kit/run's codes" }, file)),
];

/** Every file under a folder, by its path from it, with its bytes. @param {string} dir @returns {Map<string, Buffer>} */
function filesUnder(dir) {
  /** @type {Map<string, Buffer>} */
  const out = new Map();
  for (const name of /** @type {string[]} */ (readdirSync(dir, { recursive: true }))) {
    const p = join(dir, name);
    if (statSync(p).isFile()) out.set(name.split("\\").join("/"), readFileSync(p));
  }
  return out;
}

/**
 * How a leg's copy of the frozen Lens package differs from the harness's, one line per file; none when it is unedited.
 * @param {string} dir the leg's `lensbench` folder
 * @returns {string[]}
 */
export function frozenProblems(dir) {
  const given = filesUnder(FROZEN), found = filesUnder(dir);
  /** @type {string[]} */
  const out = [];
  for (const [name, bytes] of given) {
    const now = found.get(name);
    if (!now) out.push(`${name} is gone`);
    else if (!now.equals(bytes)) out.push(`${name} was changed`);
  }
  for (const name of found.keys()) if (!given.has(name)) out.push(`${name} was added`);
  return out.sort();
}

/**
 * Whether the lens reaches the camera part as the task says: on a wire from the lens part's `lens` output into an
 * input of the camera part. Null, or what is missing.
 * @param {ReadonlyArray<{ from: string, to: string }>} wires a composed record's @param {{ lens: string, camera: string }} parts
 * @returns {string | null}
 */
export function wireProblem(wires, parts) {
  const from = `${parts.lens}.out.lens`;
  if (wires.some((w) => w.from === from && w.to.startsWith(`${parts.camera}.in.`))) return null;
  return `no wire carries ${from} into an input of part ${parts.camera}`;
}

/** The package folders in a leg folder, by name. @param {string} dir */
function packageFolders(dir) {
  return readdirSync(dir, { withFileTypes: true })
    .filter((e) => e.isDirectory() && !e.name.startsWith(".") && existsSync(join(dir, e.name, "wb-package.json")))
    .map((e) => e.name);
}

/** @param {string} dir @param {string} label */
function readPackage(dir, label) {
  try { return readPackageDir(join(dir, label)); } catch (e) { if (e instanceof PackageDirError) throw new CheckTargetError(e.message); throw e; }
}

/** @param {Stats} s */
const fmt = (s) => `center (${s.x.toFixed(2)}, ${s.y.toFixed(2)}) mm, blur ${s.rms.toFixed(2)} mm`;

/**
 * A film's statistics against the trace's: the center (the first code) and the blur (the second).
 * @param {Stats} film @param {Stats} ref @param {string} what @param {string} file @param {[string, string]} codes
 * @returns {Diagnostic[]}
 */
function compare(film, ref, what, file, codes) {
  /** @type {Diagnostic[]} */
  const out = [];
  const off = Math.hypot(film.x - ref.x, film.y - ref.y);
  if (off > TOLERANCE.center) out.push(t(codes[0], `${what}: the film's light is centered at (${film.x.toFixed(2)}, ${film.y.toFixed(2)}) mm; the checker's trace of this scene through the lens on the wire puts it at (${ref.x.toFixed(2)}, ${ref.y.toFixed(2)}) mm (tolerance ${TOLERANCE.center} mm)`, "check the scene against checks.json (which way x and y run, where distance and behind are measured from, how the film's cells are ordered), and that every surface on the wire refracts the ray", file));
  const allowed = Math.max(TOLERANCE.blurFloor, TOLERANCE.blur * ref.rms);
  if (Math.abs(film.rms - ref.rms) > allowed) out.push(t(codes[1], `${what}: the film's light is spread ${film.rms.toFixed(2)} mm (RMS radius) about its center; the checker's trace gives ${ref.rms.toFixed(2)} mm (tolerance ±${allowed.toFixed(2)} mm)`, "trace rays across the whole opening each surface's semi leaves (the stop's included), each at the index its glass has at the source's wavelength (task.md, \"Wavelengths\"), to the film where checks.json puts it, and add each ray's light to the cell it lands in", file));
  return out;
}

/**
 * A camera part's `film` output: its values, or why it is not a film (of `cells` values when that is given).
 * @param {any} run @param {string} part @param {number} [cells]
 * @returns {{ values: number[], problem?: undefined } | { problem: string, values?: undefined }}
 */
function filmOf(run, part, cells) {
  let v;
  try { v = run.output(part, "film"); } catch (e) { return { problem: /** @type {Error} */ (e).message }; }
  if (!Array.isArray(v)) return { problem: `film is ${JSON.stringify(v)?.slice(0, 60)}, not a list of numbers` };
  if (cells !== undefined && v.length !== cells) return { problem: `film holds ${v.length} values, not ${cells}` };
  if (!v.every((x) => typeof x === "number" && Number.isFinite(x) && x >= 0)) return { problem: "film holds a value that is not a finite number of at least 0" };
  return { values: v };
}

/**
 * Loads a glue of the leg folder with both packages: the loaded workbench, or the diagnostics that stopped it.
 * @param {string} dir @param {string} file @param {Packages} packages @param {string} missing the code for a glue that is not there or did not build
 * @returns {Promise<{ w: any, out: Diagnostic[] }>}
 */
async function loadGlue(dir, file, packages, missing) {
  const path = join(dir, file);
  if (!existsSync(path)) return { w: null, out: [t(missing, `there is no ${file}`, `write the glue ${file} (task.md says what it holds)`, file)] };
  const w = await loadWorkbench({ packages, glue: { path: file, text: readFileSync(path, "utf8") } }, ENV);
  const out = w.diagnostics.map((d) => fromHost(d, file));
  if (!w.composed && !out.some((d) => d.severity === "error")) out.push(t(missing, `${file} did not build`, "see the diagnostics above", file));
  return { w: w.composed ? w : null, out };
}

/** The names of a composed record's parts of a Dialect. @param {any} composed @param {string} dialect @returns {string[]} */
const partsOf = (composed, dialect) => composed.parts.filter((/** @type {any} */ p) => p.dialect === dialect).map((/** @type {any} */ p) => p.name);

/**
 * Checks a leg folder.
 * @param {string} dir
 * @returns {Promise<CheckResult>}
 */
export async function checkLeg(dir) {
  if (!existsSync(dir)) throw new CheckTargetError(`${dir} does not exist`);
  /** @type {Diagnostic[]} */
  const out = [];
  /** @type {string[]} */
  const notes = [];
  /** @type {Record<string, unknown>} */
  const measured = {};
  const folders = packageFolders(dir);
  const own = folders.filter((f) => f !== LENS);
  if (!folders.includes(LENS)) out.push(t("T200", `the folder holds no ${LENS}/ (the Lens package it was given)`, `put ${LENS}/ back as it was given; if it is lost, stop and say so in your report`, "."));
  if (own.length !== 1) out.push(t("T200", `the folder holds ${own.length} package folders beside ${LENS}/, not one`, `hand in exactly one package folder of your own (with its wb-package.json) beside ${LENS}/`, "."));
  if (out.length) return done(out, notes, measured);
  const label = own[0];

  // the frozen package: unedited, and not copied into the leg's own
  const changed = frozenProblems(join(dir, LENS));
  measured.frozen = changed.length ? changed : "unedited";
  if (changed.length) {
    out.push(t("T201", `${LENS}/ is not as it was given: ${changed.join("; ")}`, `undo every change to ${LENS}/: the task is to compose with it as it is. What you needed from it and could not get is a finding for your report`, `${LENS}/wb-package.json`));
    return done(out, notes, measured);
  }
  const frozen = filesUnder(FROZEN);
  for (const [name, bytes] of filesUnder(join(dir, label))) {
    if (name === "wb-package.json" || bytes.length === 0) continue;
    const same = [...frozen].find(([, b]) => b.equals(bytes));
    if (same) out.push(t("T202", `${label}/${name} is a copy of ${LENS}/${same[0]}`, "remove it: what your package needs of the lens reaches it over a wire, and what it traces with is its own code", `${label}/${name}`));
  }

  // the leg's own package, loaded as the page loads it, its examples built and its tests run
  const files = readPackage(dir, label);
  const at = (/** @type {string} */ f) => `${label}/${f}`;
  const { pkg, diagnostics } = await loadOnePackage(label, files, ENV);
  out.push(...diagnostics.map((d) => fromHost(d, at("wb-package.json"), `${label}/`)));
  if (!pkg) return done(out, notes, measured);
  const importModule = (/** @type {string} */ p) => ENV.importUrl(/** @type {string} */ (pkg.urls.get(p)));
  const buildOptions = (/** @type {string} */ p, /** @type {any} */ mod) => moduleScope(textOf(files[p]) ?? "", mod);
  const ex = await checkExamples(pkg.loaded, { importModule, buildOptions });
  out.push(...ex.map((d) => fromHost(d, at("wb-package.json"), `${label}/`)));
  if (!ex.length && (pkg.loaded.tests ?? []).length) {
    const tr = await runTests(pkg.loaded, { importModule, buildOptions });
    out.push(...tr.diagnostics.map((d) => fromHost(d, at("wb-package.json"), `${label}/`)));
    measured.tests = { run: tr.results.length, passed: tr.results.filter((r) => r.ok).length };
  } else measured.tests = { run: 0, passed: 0 };
  const camera = pkg.name;
  measured.package = camera;

  /** @type {Packages} */
  const packages = { [LENS]: readPackage(dir, LENS), [label]: files };
  /** @type {Record<string, unknown>} */
  const checks = {};
  measured.checks = checks;
  /** Each check's film as the leg's camera offered it, by glue file. @type {Map<string, number[]>} */
  const films = new Map();
  for (const check of allChecks()) out.push(...(await playCheck(dir, check, packages, camera, notes, checks, films)));
  // the chromatic pair: one point, once blue and once red. A camera that traces both at one index gives one film.
  const [blue, red] = CHECKS.chromatic.checks;
  const b = films.get(blue.file), r = films.get(red.file);
  if (b && r) {
    const same = JSON.stringify(b) === JSON.stringify(r);
    measured.chromatic = { blue: blue.file, red: red.file, same };
    if (same) out.push(t("T217", `${red.file} and ${blue.file} give the same film, value for value: light of ${red.source.wavelength} nm and of ${blue.source.wavelength} nm was traced at one index`, `trace each source at its own wavelength: find each glass's index at that wavelength from the index and the abbe number on the lens's wire (task.md, "Wavelengths")`, red.file));
  }
  out.push(...(await playWorkbench(dir, packages, camera, notes, measured)));
  return done(out, notes, measured);
}

/**
 * One check glue: its parts and its wire, the prescribed lens, the film against the trace, and, for the check
 * checks.json names, the radius edit.
 * @param {string} dir @param {ReturnType<typeof allChecks>[number]} check @param {Packages} packages @param {string} camera the leg's Dialect
 * @param {string[]} notes @param {Record<string, unknown>} checks @param {Map<string, number[]>} films  the film the camera offered, kept by file
 * @returns {Promise<Diagnostic[]>}
 */
async function playCheck(dir, check, packages, camera, notes, checks, films) {
  const { file } = check;
  const nm = check.source.wavelength;
  const points = sourcePoints(check.source);
  /** The trace of this check's scene through a lens, at the source's wavelength. @param {any} lensNow */
  const traced = (lensNow) => filmStats(expose(atWavelength(lensNow, nm), check.film, points), check.film);
  const { w, out } = await loadGlue(dir, file, packages, "T203");
  if (!w) return out;
  const lenses = partsOf(w.composed, LENS), cameras = partsOf(w.composed, camera);
  if (lenses.length !== 1 || cameras.length !== 1) {
    out.push(t("T204", `${file} composes ${lenses.length} parts of ${LENS} and ${cameras.length} of ${camera}; a check is one of each`, "compose the one lens and the one camera with the check's scene, and nothing else of either package", file));
    return out;
  }
  const parts = { lens: lenses[0], camera: cameras[0] };
  const unwired = wireProblem(w.composed.wires, parts);
  if (unwired) { out.push(t("T205", `${file}: ${unwired}`, `wire the lens part's lens output into your camera part: the lens must reach it as data on a wire (docs/kit/compose/README.md)`, file)); return out; }
  /** @type {Record<string, unknown>} */
  const m = { wavelength: nm, wire: w.composed.wires.map((/** @type {any} */ x) => `${x.from} → ${x.to}`).find((/** @type {string} */ x) => x.startsWith(`${parts.lens}.out.lens → ${parts.camera}.in.`)) };
  checks[file] = m;
  const { session, frames } = drivenSession(w);
  const pg = session.page, run = pg.run;
  frames(FPS);
  const finish = () => { out.push(...runDiagnostics(pg, file)); session.stop(); return out; };

  // the lens on the wire is the frozen package's own output, read as the wire reads it
  let lens = run.output(parts.lens, "lens");
  const efl = run.output(parts.lens, "efl"), stopSemi = lens?.find((/** @type {any} */ s) => s.stop)?.semi;
  m.lens = { efl, stopSemi, surfaces: lens?.length ?? 0 };
  if (!(Math.abs(efl - check.lens.efl) < 0.01 && Math.abs(stopSemi - check.lens.stopSemi) < 0.01)) {
    out.push(t("T206", `${file}: its lens has a focal length of ${Number(efl).toFixed(3)} mm and a stop opening of ${Number(stopSemi).toFixed(3)} mm; the check's lens has ${check.lens.efl} and ${check.lens.stopSemi}`, check.where, file));
    return finish();
  }
  const cells = check.film.cols * check.film.rows;
  const first = filmOf(run, parts.camera, cells);
  if (!first.values) {
    out.push(t("T207", `${file}: part ${parts.camera} offers no film of ${check.film.cols} by ${check.film.rows} cells on a value output named film: ${first.problem}`, `offer the film as a value output named film, a list of cols × rows numbers, row by row from the bottom left (task.md, "The film"), and give the check's film the grid checks.json says`, file));
    return finish();
  }
  films.set(file, first.values);
  const film = filmStats(first.values, check.film), ref = traced(lens);
  m.film = film; m.reference = ref;
  if (film.total === 0) {
    out.push(t("T208", `${file}: the film is dark after a second of play: every cell is 0 (the checker's trace lights it at (${ref.x.toFixed(2)}, ${ref.y.toFixed(2)}) mm)`, "check that your camera part steps once the lens is on its wire: a part on a demand clock steps at the run's first instant and then only when something reaches it, such as a new value on a wire (docs/kit/run/README.md, \"A demand part\"), so see that its step exposes the film when the lens it reads is new; and check the scene against checks.json", file));
    return finish();
  }
  out.push(...compare(film, ref, file, file, ["T209", "T210"]));
  let note = `${file}: ${m.wire}; at ${nm} nm, film ${fmt(film)} (trace: ${fmt(ref)})`;

  if (CHECKS.edit.check === file) {
    const { surface, radius } = CHECKS.edit;
    const was = lens[surface].radius;
    const record = w.rebuild(parts.lens, { ...run.params(parts.lens) }, { args: { [`${parts.lens}.surface#${surface}:0`]: radius } });
    run.inputNow({ kind: "rebuild", part: parts.lens, record });
    frames(FPS);
    lens = run.output(parts.lens, "lens");
    if (lens[surface].radius !== radius) throw new Error(`the lens part's surface ${surface} has radius ${lens[surface].radius} after the edit to ${radius}`);
    const second = filmOf(run, parts.camera, cells);
    const after = second.values ? filmStats(second.values, check.film) : { total: 0, x: 0, y: 0, rms: 0 };
    const refAfter = traced(lens);
    const same = !!second.values && JSON.stringify(second.values) === JSON.stringify(first.values);
    m.edit = { surface, was, radius, changed: !same, film: after, reference: refAfter };
    const what = `${file}, after surface ${surface}'s radius went from ${was} to ${radius} in the lens part`;
    if (!second.values) out.push(t("T212", `${what}: ${second.problem}`, "keep offering the film when the lens on the wire changes", file));
    else if (same) out.push(t("T211", `${what}: the film did not change (the checker's trace moves its blur from ${ref.rms.toFixed(2)} to ${refAfter.rms.toFixed(2)} mm)`, "expose the film again whenever the lens on the wire changes: read the lens from your part's input at each step, not once", file));
    else {
      const wrong = compare(after, refAfter, what, file, ["T212", "T212"]);
      out.push(...wrong);
    }
    note += `; after radius ${was} → ${radius}: film ${fmt(after)} (trace: ${fmt(refAfter)})`;
  }
  notes.push(note);
  return finish();
}

/**
 * The leg's workbench: it composes a lens and a camera with the lens on a wire between them, and after two seconds of
 * play a camera part's film has light on it.
 * @param {string} dir @param {Packages} packages @param {string} camera @param {string[]} notes @param {Record<string, unknown>} measured
 * @returns {Promise<Diagnostic[]>}
 */
async function playWorkbench(dir, packages, camera, notes, measured) {
  const file = "workbench.js";
  const { w, out } = await loadGlue(dir, file, packages, "T213");
  if (!w) return out;
  const lenses = partsOf(w.composed, LENS), cameras = partsOf(w.composed, camera);
  const pair = lenses.flatMap((lens) => cameras.map((c) => ({ lens, camera: c }))).find((p) => wireProblem(w.composed.wires, p) === null);
  if (!pair) {
    out.push(t("T214", `${file} composes ${lenses.length} parts of ${LENS} and ${cameras.length} of ${camera}, and no wire carries a lens part's lens output into a camera part`, "compose a lens and your camera, and wire the lens part's lens output into the camera part", file));
    return out;
  }
  const { session, frames } = drivenSession(w);
  frames(2 * FPS);
  const got = filmOf(session.page.run, pair.camera);
  const total = got.values ? got.values.reduce((a, b) => a + b, 0) : 0;
  if (!got.values) out.push(t("T215", `${file}: part ${pair.camera} offers no film on a value output named film: ${got.problem}`, "offer the film as a value output named film (task.md, \"The film\")", file));
  else if (total === 0) out.push(t("T215", `${file}: the film is dark after two seconds of play: every cell is 0`, "put something in the scene where the lens sees it, and check that your camera part steps once the lens is on its wire (docs/kit/run/README.md, \"A demand part\")", file));
  // both packages' views on one page: the layout places a view of the lens part and one of the camera part, and each is handed a snapshot
  const views = placedViews(session.layout).filter((v) => session.viewSnapshot(v.part, v.view));
  for (const [what, part] of [["lens", pair.lens], ["camera", pair.camera]]) {
    if (!views.some((v) => v.part === part)) out.push(t("T216", `${file} places no view of the ${what} part ${part}: both packages' views belong on the page`, `place a view of each part by its handle in the glue's layout (docs/kit/compose/README.md, "Layout"); a view is declared in its package's UI (docs/kit/API.md, "Views")`, file));
  }
  measured.workbench = { lens: pair.lens, camera: pair.camera, parts: w.composed.parts.map((/** @type {any} */ p) => `${p.name} (${p.dialect})`), views: views.map((v) => `${v.part}.${v.view}`), film: { cells: got.values?.length ?? 0, lit: got.values?.filter((v) => v > 0).length ?? 0, total } };
  notes.push(`${file}: ${pair.lens}.out.lens reaches ${pair.camera}; its film has light in ${got.values?.filter((v) => v > 0).length ?? 0} of ${got.values?.length ?? 0} cells; views placed ${views.map((v) => `${v.part}.${v.view}`).join(", ") || "none"}`);
  out.push(...runDiagnostics(session.page, file));
  session.stop();
  return out;
}

/** @param {Diagnostic[]} out @param {string[]} notes @param {Record<string, unknown>} measured @returns {CheckResult} */
const done = (out, notes, measured) => ({ ok: !out.some((d) => d.severity === "error"), diagnostics: out, notes, measured });
