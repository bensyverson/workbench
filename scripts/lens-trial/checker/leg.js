// The Lens Bench trial's leg check. The leg folder holds one package folder and `workbench.js` (the glue). The
// package is loaded as the workbench page loads it (kit/page/host/load.js), its examples built and its manifest tests
// run; each of the two prescribed examples is played alone as a page preset (the host's loadPreset and createSession)
// and its `efl` and `bfl` outputs are compared with this checker's own paraxial trace of the published prescription;
// its Grips are dragged and its Controls played on the page; then the glue is loaded and played. The T1xx codes are
// the trial's own; every K, S, H, N, J and LOAD error is the kit's or the host's.

import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { readPackageDir, PackageDirError } from "../../pkg/dir.js";
import { checkExamples, textOf } from "../../../kit/package/index.js";
import { runTests } from "../../../kit/page/index.js";
import { moduleScope } from "../../../kit/define/index.js";
import { loadOnePackage, loadPreset, loadWorkbench } from "../../../kit/page/host/load.js";
import { ENV, drivenSession } from "./env.js";
import { trace, surfacesOf } from "./paraxial.js";

/** @typedef {{ code: string, severity: "error" | "warning", message: string, fix: string, file: string, line: number }} Diagnostic */
/** @typedef {{ ok: boolean, diagnostics: Diagnostic[], notes: string[], measured: Record<string, unknown> }} CheckResult */

/** The leg folder is missing, or holds no package folder. */
export class CheckTargetError extends Error {}

/** How close a reported EFL or BFL must be to the checker's trace: a fraction of the traced EFL (0.5%). */
export const TOLERANCE = 0.005;

/** Frames a second on the checker's page. */
const FPS = 60;

/** The two prescribed examples: the manifest path the task names, and the harness's prescription file. */
export const PRESCRIBED = Object.freeze([
  { example: "examples/double-gauss.js", file: "double-gauss.json" },
  { example: "examples/sonnar.js", file: "sonnar.json" },
]);

const DATA = new URL("../data/", import.meta.url);
const readData = (/** @type {string} */ f) => JSON.parse(readFileSync(new URL(f, DATA), "utf8"));

/** The checker's reference EFL and BFL for a prescription file. @param {string} file */
export function reference(file) {
  return trace(surfacesOf(readData(file), readData("glasses.json").glasses));
}

/** @param {string} code @param {string} message @param {string} fix @param {string} [file] @returns {Diagnostic} */
const t = (code, message, fix, file = "wb-package.json") => ({ code, severity: "error", message, fix, file, line: 1 });

/**
 * A host diagnostic as the checker prints it: its own file under `prefix` (the package folder), else `file`.
 * @param {any} d @param {string} file @param {string} [prefix] @returns {Diagnostic}
 */
const fromHost = (d, file, prefix = "") => ({ code: d.code, severity: d.severity === "warning" ? "warning" : "error", message: d.message, fix: d.fix ?? "see the code's documentation", file: typeof d.file === "string" && d.file && !d.file.startsWith("data:") ? prefix + d.file : file, line: d.line ?? 1 });

/** The H and N diagnostics of a session's page and run. @param {any} pg @param {string} file */
const runDiagnostics = (pg, file) => [
  ...pg.diagnostics.map((/** @type {any} */ d) => fromHost({ ...d, fix: d.fix ?? "see kit/page's codes" }, file)),
  ...pg.run.diagnostics.map((/** @type {any} */ d) => fromHost({ ...d, message: `${d.part ? `${d.part}: ` : ""}${d.message} (at T=${d.T})`, fix: d.fix ?? "see kit/run's codes" }, file)),
];

/** The shown list as text, and its op count. @param {any} pg */
function shown(pg) {
  const view = pg.status().view;
  const list = view ? pg.run.snapshot(view.part)?.draws?.[view.port] ?? null : null;
  return { text: JSON.stringify(list), ops: Array.isArray(list) ? list.length : 0 };
}

/** The one package folder in a leg folder, by name. @param {string} dir */
function packageFolders(dir) {
  return readdirSync(dir, { withFileTypes: true })
    .filter((e) => e.isDirectory() && !e.name.startsWith(".") && existsSync(join(dir, e.name, "wb-package.json")))
    .map((e) => e.name);
}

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
  if (folders.length !== 1) {
    out.push(t("T100", `the folder holds ${folders.length} package folders, not one`, "hand in exactly one package folder (with its wb-package.json) beside workbench.js", "."));
    if (!folders.length) return done(out, notes, measured);
  }
  const label = folders[0];
  let files;
  try { files = readPackageDir(join(dir, label)); } catch (e) { if (e instanceof PackageDirError) throw new CheckTargetError(e.message); throw e; }
  const at = (/** @type {string} */ f) => `${label}/${f}`;
  const { pkg, diagnostics } = await loadOnePackage(label, files, ENV);
  out.push(...diagnostics.map((d) => fromHost(d, at("wb-package.json"), `${label}/`)));
  if (!pkg) return done(out, notes, measured);
  const loaded = pkg.loaded;
  /** @param {string} p */
  const importModule = (p) => ENV.importUrl(/** @type {string} */ (pkg.urls.get(p)));
  const buildOptions = (/** @type {string} */ p, /** @type {any} */ mod) => moduleScope(textOf(files[p]) ?? "", mod);
  const ex = await checkExamples(loaded, { importModule, buildOptions });
  out.push(...ex.map((d) => fromHost(d, at("wb-package.json"), `${label}/`)));
  if (!ex.length && (loaded.tests ?? []).length) {
    const tr = await runTests(loaded, { importModule, buildOptions });
    out.push(...tr.diagnostics.map((d) => fromHost(d, at("wb-package.json"), `${label}/`)));
    measured.tests = { run: tr.results.length, passed: tr.results.filter((r) => r.ok).length };
  } else measured.tests = { run: 0, passed: 0 };
  const examples = loaded.examples ?? [];
  const uiFile = at(manifestEntry(files, "ui"));
  const ui = loaded.ui;
  if (!Object.keys(ui?.grips ?? {}).length) out.push(t("T106", "the UI declares no Grip, so a person cannot drag a radius on the stage", "declare a Grip in your UI's grips whose target is a surface's radius (docs/kit/API.md, defineUI)", uiFile));
  if (Object.keys(ui?.controls ?? {}).length < 2) out.push(t("T109", `the UI declares ${Object.keys(ui?.controls ?? {}).length} Controls; the task asks for the field and the aperture`, "declare a Control for the field and one for the aperture in your UI's controls (docs/kit/API.md, defineUI, \"Controls\")", uiFile));
  if (!ex.length) {
    for (const { example, file } of PRESCRIBED) {
      if (!examples.includes(example)) { out.push(t("T101", `the manifest's examples do not list ${example}`, `write ${example} from prescriptions/${file} and list it in "examples"`, at("wb-package.json"))); continue; }
      out.push(...(await playExample(label, files, example, file, notes, measured)));
    }
  }
  out.push(...(await playGlue(dir, label, files, notes, measured)));
  return done(out, notes, measured);
}

/** @param {Record<string, string | Uint8Array>} files @param {string} which */
function manifestEntry(files, which) {
  try { return JSON.parse(textOf(files["wb-package.json"]) ?? "{}").entry?.[which] ?? "wb-package.json"; } catch { return "wb-package.json"; }
}

/** A number output, or why not. @param {any} run @param {string} part @param {string} name */
function numberOutput(run, part, name) {
  try {
    const v = run.output(part, name);
    return typeof v === "number" && Number.isFinite(v) ? { value: v } : { problem: `${name} is ${JSON.stringify(v)}, not a finite number` };
  } catch (e) { return { problem: /** @type {Error} */ (e).message }; }
}

/**
 * One prescribed example played alone, as the page plays a package's example (a preset): its outputs against the
 * trace, its picture, its Grips dragged and its Controls played.
 * @param {string} label @param {Record<string, string | Uint8Array>} files @param {string} example @param {string} file
 * @param {string[]} notes @param {Record<string, unknown>} measured
 * @returns {Promise<Diagnostic[]>}
 */
async function playExample(label, files, example, file, notes, measured) {
  /** @type {Diagnostic[]} */
  const out = [];
  const where = `${label}/${example}`;
  const loaded = await loadPreset({ packages: { [label]: files }, package: JSON.parse(textOf(files["wb-package.json"]) ?? "{}").name, example }, ENV);
  out.push(...loaded.diagnostics.map((d) => fromHost(d, where, `${label}/`)));
  if (!loaded.composed) return out;
  const { session, frames } = drivenSession(loaded);
  const pg = session.page;
  frames(FPS);
  const part = loaded.composed.parts.find((/** @type {any} */ p) => p.name !== "page" && p.layer === undefined)?.name;
  const ref = reference(file);
  /** @type {Record<string, unknown>} */
  const m = { reference: ref };
  measured[example] = m;
  for (const [name, refValue, code] of /** @type {[string, number, string][]} */ ([["efl", ref.efl, "T103"], ["bfl", ref.bfl, "T104"]])) {
    const got = numberOutput(pg.run, part, name);
    if (got.problem !== undefined) { out.push(t("T102", `${example}: no number from the value output ${name}: ${got.problem}`, `offer ${name}, in millimeters, as a value output of your Dialect`, where)); continue; }
    m[name] = got.value;
    if (Math.abs(/** @type {number} */ (got.value) - refValue) > TOLERANCE * ref.efl) out.push(t(code, `${example}: ${name} is ${got.value.toFixed(3)} mm; a paraxial trace of the prescription gives ${refValue.toFixed(3)} mm (tolerance ±${(TOLERANCE * ref.efl).toFixed(2)} mm)`, `check the example against prescriptions/${file}, and your trace's ${name}`, where));
  }
  const before = shown(pg);
  m.ops = before.ops;
  if (before.ops === 0) out.push(t("T105", `${example}: the shown picture is empty`, "draw the cross-section and the rays in the Draw output your UI's stage shows", where));
  // the Grips: each enabled one dragged a little each way, on a fresh page, until one changes the EFL
  const grips = session.grips();
  m.grips = grips.map((/** @type {any} */ g) => `${g.grip}#${g.index} ${g.kind} → ${g.to}${g.disabled ? ` (disabled: ${g.disabled.code})` : ""}`);
  const enabled = grips.filter((/** @type {any} */ g) => !g.disabled);
  if (!enabled.length) out.push(t("T107", `${example}: no enabled Grip on the stage (${grips.length} listed)`, "give each surface a Grip whose target is its radius as the Program writes it (a literal)", where));
  else {
    const moved = await dragUntilChange(loaded, enabled, part);
    m.drag = moved;
    if (!moved.changed) out.push(t("T108", `${example}: dragging each Grip on the stage changed neither the EFL nor the picture`, "target a surface's radius with the Grip, and trace the lens again when it changes", where));
  }
  // the Controls: each playable one, on a fresh page, against the picture
  const played = playControls(loaded);
  m.controls = played;
  const changed = played.filter((c) => c.changed).length;
  if (changed < 2) out.push(t("T110", `${example}: ${changed} of the Controls changed the picture when played; the field and the aperture each should`, "trace the rays from the field angle and the aperture the Controls set", where));
  out.push(...runDiagnostics(pg, where));
  const drag = /** @type {any} */ (m.drag);
  notes.push(`${example}: efl ${fmt(m.efl)} (trace ${ref.efl.toFixed(3)}), bfl ${fmt(m.bfl)} (trace ${ref.bfl.toFixed(3)}), ${before.ops} ops shown, ${grips.length} Grips${drag?.changed ? ` (dragging ${drag.grip} wrote ${drag.to} = ${drag.value}, efl ${fmt(drag.efl[0])} → ${fmt(drag.efl[1])})` : ""}, controls ${played.map((c) => `${c.name}${c.changed ? " (changed the picture)" : ""}`).join(", ") || "none"}`);
  return out;
}

/** @param {unknown} v */
const fmt = (v) => (typeof v === "number" ? v.toFixed(3) : "none");

/**
 * Drags enabled Grips, each on a fresh session, until one changes the EFL or the picture.
 * @param {any} loaded @param {any[]} grips @param {string} part
 */
async function dragUntilChange(loaded, grips, part) {
  const tries = [[24, 0], [-24, 0], [0, 24], [0, -24]];
  for (const g of grips) {
    for (const [dx, dy] of tries) {
      const { session, frames } = drivenSession(loaded);
      frames(FPS);
      const fresh = session.grips().find((/** @type {any} */ x) => x.grip === g.grip && x.index === g.index);
      if (!fresh || fresh.disabled) continue;
      const before = { efl: numberOutput(session.page.run, part, "efl").value, list: shown(session.page).text };
      const drag = session.grab({ part: fresh.part, grip: fresh.grip, index: fresh.index }, fresh.x, fresh.y);
      drag.move(fresh.x + dx / 2, fresh.y + dy / 2); frames(2);
      drag.move(fresh.x + dx, fresh.y + dy); frames(2);
      const commit = drag.release();
      frames(FPS / 2);
      const after = { efl: numberOutput(session.page.run, part, "efl").value, list: shown(session.page).text };
      if (after.efl !== before.efl || after.list !== before.list) return { changed: true, grip: `${g.grip}#${g.index}`, to: commit.to, value: commit.value, efl: [before.efl, after.efl] };
    }
  }
  return { changed: false };
}

/** A Control's record moved well away from its starting value, or null for a kind the checker does not play. @param {any} c */
function recordFor(c) {
  const d = c.decl ?? {};
  switch (c.kind) {
    case "number": { const far = Math.abs(d.max - d.value) >= Math.abs(d.value - d.min) ? d.max : d.min; return { value: d.value + 0.75 * (far - d.value) }; }
    case "toggle": return { value: !d.value };
    case "choice": { const other = (d.options ?? []).find((/** @type {string} */ o) => o !== d.value); return other === undefined ? null : { value: other }; }
    case "vector": return { value: d.max === undefined ? null : Array.from({ length: d.dims }, () => d.max) };
    case "buttons": return Object.fromEntries((d.buttons ?? []).map((/** @type {string} */ b, /** @type {number} */ i) => [b, i === 0]));
    default: return null;
  }
}

/**
 * Plays each Control the page lists, each on a fresh session: its record moved away from the start, then a second.
 * @param {any} loaded
 * @returns {Array<{ name: string, kind: string, changed: boolean, skipped?: string }>}
 */
function playControls(loaded) {
  const probe = drivenSession(loaded);
  const list = probe.session.page.controls();
  probe.session.stop();
  return list.map((/** @type {any} */ c) => {
    const record = recordFor(c);
    if (!record) return { name: c.name, kind: c.kind, changed: false, skipped: "a kind the checker does not play" };
    const { session, frames } = drivenSession(loaded);
    frames(FPS);
    const before = shown(session.page).text;
    const refused = session.control(c.name, record, c.to ? { phase: "preview" } : {});
    frames(FPS);
    const changed = shown(session.page).text !== before;
    session.stop();
    return { name: c.name, kind: c.kind, changed, ...(refused.length ? { skipped: refused.map((/** @type {any} */ r) => r.code).join(" ") } : {}) };
  });
}

/**
 * The glue: workbench.js loaded with the package as the page loads a workbench, then played for two seconds.
 * @param {string} dir @param {string} label @param {Record<string, string | Uint8Array>} files @param {string[]} notes @param {Record<string, unknown>} measured
 * @returns {Promise<Diagnostic[]>}
 */
async function playGlue(dir, label, files, notes, measured) {
  const gluePath = join(dir, "workbench.js");
  if (!existsSync(gluePath)) return [t("T111", "there is no workbench.js", "write the glue as workbench.js in your folder, beside the package", "workbench.js")];
  /** @type {Diagnostic[]} */
  const out = [];
  const w = await loadWorkbench({ packages: { [label]: files }, glue: { path: "workbench.js", text: readFileSync(gluePath, "utf8") } }, ENV);
  out.push(...w.diagnostics.map((d) => fromHost(d, "workbench.js")));
  if (!w.composed) { if (!out.some((d) => d.severity === "error")) out.push(t("T111", "the glue did not build", "see the diagnostics above", "workbench.js")); return out; }
  const name = w.packages[0]?.name;
  const parts = w.composed.parts.filter((/** @type {any} */ p) => p.dialect === name);
  if (!parts.length) out.push(t("T112", `no part of the glue is a ${name}`, "add a part of your package with .part(<builder>)", "workbench.js"));
  const { session, frames } = drivenSession(w);
  frames(2 * FPS);
  const s = shown(session.page);
  if (s.ops === 0) out.push(t("T113", "the glue's shown picture is empty after two seconds", "show your package's Draw output", "workbench.js"));
  measured.glue = { parts: parts.map((/** @type {any} */ p) => p.name), ops: s.ops, grips: session.grips().length, controls: session.page.controls().map((/** @type {any} */ c) => c.name) };
  notes.push(`workbench.js: parts ${parts.map((/** @type {any} */ p) => p.name).join(", ") || "none"}, ${s.ops} ops shown, ${session.grips().length} Grips`);
  out.push(...runDiagnostics(session.page, "workbench.js"));
  return out;
}

/** @param {Diagnostic[]} out @param {string[]} notes @param {Record<string, unknown>} measured @returns {CheckResult} */
const done = (out, notes, measured) => ({ ok: !out.some((d) => d.severity === "error"), diagnostics: out, notes, measured });
