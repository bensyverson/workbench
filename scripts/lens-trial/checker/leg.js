// The Lens Bench trial's leg check. The leg folder holds one package folder and `workbench.js` (the glue). The
// package is loaded as the workbench page loads it (kit/page/host/load.js), its examples built and its manifest tests
// run; each of the two prescribed examples is played alone as a page preset (the host's loadPreset and createSession)
// and its `efl` and `bfl` outputs are compared with this checker's own paraxial trace of the published prescription;
// its Grips are dragged and its Controls played on the page; then the glue is loaded and played. The T1xx codes are
// the trial's own; every K, S, H, N, J, U and LOAD error is the kit's or the host's.
//
// Two modes (MODES). "draw" is the 2026-11-29 run's: the picture is the Draw list the UI's stage shows, and a Grip is
// dragged over the canvas. "view" is the view contract's leg: the picture is a declared web view (a stage or a Draw
// output is T114), what is compared is what the view's element is handed (the part's state and each placed view's
// snapshot), and a Grip is dragged as a view drags it, by wb-grip events in the view's frame. A checker in Node runs
// no element: that the view draws is read from a screenshot.

import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { readPackageDir, PackageDirError } from "../../pkg/dir.js";
import { checkExamples, textOf } from "../../../kit/package/index.js";
import { runTests } from "../../../kit/page/index.js";
import { moduleScope } from "../../../kit/define/index.js";
import { loadOnePackage, loadPreset, loadWorkbench } from "../../../kit/page/host/load.js";
import { placedViews } from "../../../kit/page/host/view-feed.js";
import { loadRenders, renderViews } from "../../../kit/page/host/view-check.js";
import { fuzzWorkbench, formatFailure } from "../../../kit/page/host/view-fuzz.js";
import { parseMarkup, gesturesOf } from "../../../kit/view/index.js";
import { ENV, drivenSession } from "./env.js";
import { trace, surfacesOf } from "./paraxial.js";

/** @typedef {{ code: string, severity: "error" | "warning", message: string, fix: string, file: string, line: number }} Diagnostic */
/** @typedef {{ ok: boolean, diagnostics: Diagnostic[], notes: string[], measured: Record<string, unknown> }} CheckResult */

/** The leg folder is missing, or holds no package folder. */
export class CheckTargetError extends Error {}

/** What the leg's picture is: a Draw list on the stage (the 2026-11-29 run), or a declared web view. */
export const MODES = Object.freeze(/** @type {const} */ (["draw", "view", "render"]));
/** @typedef {"draw" | "view" | "render"} Mode */
/** Whether the leg's picture is a declared view: the view leg's, and the render leg's (a view whose module exports a pure render). @param {Mode} mode */
const viewish = (mode) => mode !== "draw";
/** How many interactions the kit's fuzzer sends each example and the glue in render mode, and its seed: the same on every run, so a failure repeats. */
const FUZZ = Object.freeze({ seed: 1, steps: 120 });

/** Where the kit's documentation teaches a render view, as a leg's folder names it. */
const RENDER_DOC = 'docs/kit/API.md, "Views: a package\'s web views"';

/**
 * Render mode's run of a loaded workbench (a preset or the glue): which native inputs its render views bind, on the
 * run's first snapshots, and the kit's generated fuzzer over its declared Controls, params and Grips (T118, with the
 * seed and the shortest prefix that reproduces the failure). The render check on the first frames ran when it loaded.
 * @param {any} loaded @param {string} where  the file a problem is reported in @param {string} what  as the note names it @param {string[]} notes
 * @returns {Promise<{ out: Diagnostic[], render: Record<string, unknown> }>}
 */
async function renderRun(loaded, where, what, notes) {
  /** @type {Diagnostic[]} */
  const out = [];
  const { renders } = await loadRenders(loaded, ENV.importUrl);
  /** @type {string[]} */
  const bound = [];
  const { session, frames } = drivenSession(loaded);
  frames(2);
  for (const v of renderViews(loaded)) {
    if (!Object.hasOwn(renders, v.key)) continue;
    try {
      const parsed = parseMarkup(String(renders[v.key](session.viewSnapshot(v.part, v.view))));
      if (parsed.ok) for (const g of gesturesOf(parsed.nodes).gestures) if (g.kind === "bind") bound.push(`${v.view}: ${g.name}`);
    } catch { /* a render that throws here is the render check's to report */ }
  }
  session.stop();
  const r = fuzzWorkbench(loaded, { ...FUZZ, renders });
  if (r.failure) out.push(t("T118", `${what}: ${formatFailure(r)}`, "make the page hold for every interaction its declarations allow: guard what a render reads (a list that may be empty, a value at its range's edge, text with < or & in it), and keep the step total", where));
  notes.push(`${what}: fuzzed ${r.interactions.length} interactions (seed ${FUZZ.seed}), ${r.checked.renders} renders checked${r.skipped.length ? `; not fuzzed: ${r.skipped.join("; ")}` : ""}`);
  return { out, render: { bound, fuzz: { seed: FUZZ.seed, interactions: r.interactions.length, renders: r.checked.renders, skipped: r.skipped, failure: r.failure ? { code: r.failure.code, message: r.failure.message, at: r.failure.at } : null } } };
}

/** Where the kit's documentation teaches a view, as a leg's folder names it. */
const VIEW_DOC = 'docs/kit/API.md, "Views: a package\'s web views"';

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

/** The shown list as text, and its op count. @param {any} pg */
function shown(pg) {
  const view = pg.status().view;
  const list = view ? pg.run.snapshot(view.part)?.draws?.[view.port] ?? null : null;
  return { text: JSON.stringify(list), ops: Array.isArray(list) ? list.length : 0 };
}

/** The views of `part` the page's layout places. @param {any} session @param {string} [part] @returns {Array<{ part: string, view: string }>} */
const placed = (session, part) => placedViews(session.layout).filter((v) => part === undefined || v.part === part);

/**
 * What a part's views are handed, as text to compare: the part's state, and each placed view's reads and Grips. Its
 * `views` are the placed views that got a snapshot; its `grips` each Grip a view with a frame was handed, with the
 * view and its frame's extent.
 * @param {any} session @param {string} part
 */
function handed(session, part) {
  const snaps = placed(session, part).map((v) => ({ view: v.view, snap: session.viewSnapshot(v.part, v.view) })).filter((x) => x.snap);
  return {
    text: JSON.stringify({ state: session.page.run.state(part), views: snaps.map((x) => ({ view: x.view, reads: x.snap.reads, grips: x.snap.grips })) }),
    views: snaps.map((x) => x.view),
    grips: snaps.flatMap((x) => (x.snap.frame?.extent ? x.snap.grips.map((/** @type {any} */ g) => ({ ...g, view: x.view, extent: x.snap.frame.extent })) : [])),
  };
}

/** The picture as text, by mode: the shown Draw list, or what the part's views are handed. @param {Mode} mode @param {any} session @param {string} part */
const pictureText = (mode, session, part) => (viewish(mode) ? handed(session, part).text : shown(session.page).text);

/** The one package folder in a leg folder, by name. @param {string} dir */
function packageFolders(dir) {
  return readdirSync(dir, { withFileTypes: true })
    .filter((e) => e.isDirectory() && !e.name.startsWith(".") && existsSync(join(dir, e.name, "wb-package.json")))
    .map((e) => e.name);
}

/**
 * Checks a leg folder.
 * @param {string} dir
 * @param {{ mode?: Mode }} [options]  `mode` is "draw" unless given
 * @returns {Promise<CheckResult>}
 */
export async function checkLeg(dir, options = {}) {
  const mode = options.mode ?? "draw";
  if (!MODES.includes(mode)) throw new TypeError(`the mode is one of ${MODES.join(", ")}, not ${JSON.stringify(mode)}`);
  if (!existsSync(dir)) throw new CheckTargetError(`${dir} does not exist`);
  /** @type {Diagnostic[]} */
  const out = [];
  /** @type {string[]} */
  const notes = [];
  /** @type {Record<string, unknown>} */
  const measured = { mode };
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
  if (viewish(mode)) out.push(...viewRule(loaded, uiFile, at(manifestEntry(files, "dialect"))));
  if (mode === "render") {
    for (const [name, v] of Object.entries(/** @type {Record<string, any>} */ (ui?.views ?? {}))) {
      if (typeof v.render !== "string") out.push(t("T116", `the view '${name}' is a custom element (${JSON.stringify(v.element)}); in this trial a view is a pure render function in the kit's shell`, `declare it with render: "./<file>.js", a package file that exports render(snapshot), and remove element and module (${RENDER_DOC})`, uiFile));
    }
  }
  if (!Object.keys(ui?.grips ?? {}).length) out.push(t("T106", `the UI declares no Grip, so a person cannot drag a radius ${viewish(mode) ? "in the view" : "on the stage"}`, "declare a Grip in your UI's grips whose target is a surface's radius (docs/kit/API.md, defineUI)", uiFile));
  if (Object.keys(ui?.controls ?? {}).length < 2) out.push(t("T109", `the UI declares ${Object.keys(ui?.controls ?? {}).length} Controls; the task asks for the field and the aperture`, "declare a Control for the field and one for the aperture in your UI's controls (docs/kit/API.md, defineUI, \"Controls\")", uiFile));
  if (!ex.length) {
    for (const { example, file } of PRESCRIBED) {
      if (!examples.includes(example)) { out.push(t("T101", `the manifest's examples do not list ${example}`, `write ${example} from prescriptions/${file} and list it in "examples"`, at("wb-package.json"))); continue; }
      out.push(...(await playExample(mode, label, files, example, file, notes, measured)));
    }
  }
  out.push(...(await playGlue(mode, dir, label, files, notes, measured)));
  if (mode === "render" && !Object.values(measured).some((m) => /** @type {any} */ (m)?.render?.bound?.length)) {
    out.push(t("T117", "no view's markup binds a native input: the task asks for one inside a view, beside the page's generated controls", `put an <input …/> in a view's markup and bind it to a Control with wb-control (${RENDER_DOC}, the gesture attributes)`, uiFile));
  }
  return done(out, notes, measured);
}

/**
 * The view leg's rule, on the loaded package: the picture is a declared view, so a stage and a Draw output are each
 * T114, and a UI with no view is T115.
 * @param {any} loaded @param {string} uiFile @param {string} dialectFile @returns {Diagnostic[]}
 */
function viewRule(loaded, uiFile, dialectFile) {
  /** @type {Diagnostic[]} */
  const out = [];
  const ui = loaded.ui;
  if (ui?.stage !== undefined && ui.stage !== null) out.push(t("T114", `the UI declares a stage (${JSON.stringify(ui.stage)}); in this trial the picture is a declared view, not a stage`, `remove stage, and declare the cross-section in your UI's views: a custom element your package's module defines (${VIEW_DOC})`, uiFile));
  for (const o of Object.values(/** @type {Record<string, any>} */ (loaded.dialect?.seams?.out ?? {}))) {
    if (o.seam?.kind === "draw") out.push(t("T114", `the Dialect offers the Draw output '${o.name}'; in this trial the picture is a declared view, not a Draw list`, `remove the output; keep what the picture needs in the state, and draw it in your view's element (${VIEW_DOC})`, dialectFile));
  }
  if (!Object.keys(ui?.views ?? {}).length) out.push(t("T115", "the UI declares no view, so the page has no picture of the lens", `declare the cross-section in your UI's views, with the frame it draws in (${VIEW_DOC})`, uiFile));
  return out;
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
 * @param {Mode} mode @param {string} label @param {Record<string, string | Uint8Array>} files @param {string} example @param {string} file
 * @param {string[]} notes @param {Record<string, unknown>} measured
 * @returns {Promise<Diagnostic[]>}
 */
async function playExample(mode, label, files, example, file, notes, measured) {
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
  /** What the note says of the picture. */
  let pictured;
  /** @type {any[]} */
  let grips;
  if (viewish(mode)) {
    const now = handed(session, part);
    m.views = now.views;
    pictured = `${now.views.length} view${now.views.length === 1 ? "" : "s"} placed${now.views.length ? ` (${now.views.join(", ")})` : ""}`;
    if (!now.views.length) out.push(t("T105", `${example}: the page places no view of the lens`, `declare the cross-section in your UI's views; a package shown alone shows its views in tabs, or by its UI's layout (${VIEW_DOC})`, where));
    // the Grips a view is handed: each enabled one dragged a little each way in its frame, on a fresh page
    grips = pg.grips().filter((/** @type {any} */ g) => g.part === part);
    m.grips = grips.map((/** @type {any} */ g) => `${g.grip}#${g.index} ${g.kind} → ${g.to}${g.disabled ? ` (disabled: ${g.disabled.code})` : ""}`);
    const enabled = now.grips.filter((/** @type {any} */ g) => !g.disabled);
    if (!enabled.length) out.push(t("T107", `${example}: no view is handed an enabled Grip (${grips.length} declared for this lens, ${now.grips.length} in a view's frame)`, "give the view the frame the Grips' points are in, and give each surface a Grip whose target is its radius as the Program writes it (a literal)", where));
    else {
      const moved = dragViewUntilChange(loaded, enabled, part);
      m.drag = moved;
      if (!moved.changed) out.push(t("T108", `${example}: dragging each Grip in its view (wb-grip) changed neither the EFL nor what the view is handed`, "target a surface's radius with the Grip, and trace the lens again when it changes", where));
    }
  } else {
    const before = shown(pg);
    m.ops = before.ops;
    pictured = `${before.ops} ops shown`;
    if (before.ops === 0) out.push(t("T105", `${example}: the shown picture is empty`, "draw the cross-section and the rays in the Draw output your UI's stage shows", where));
    // the Grips: each enabled one dragged a little each way, on a fresh page, until one changes the EFL
    grips = session.grips();
    m.grips = grips.map((/** @type {any} */ g) => `${g.grip}#${g.index} ${g.kind} → ${g.to}${g.disabled ? ` (disabled: ${g.disabled.code})` : ""}`);
    const enabled = grips.filter((/** @type {any} */ g) => !g.disabled);
    if (!enabled.length) out.push(t("T107", `${example}: no enabled Grip on the stage (${grips.length} listed)`, "give each surface a Grip whose target is its radius as the Program writes it (a literal)", where));
    else {
      const moved = await dragUntilChange(loaded, enabled, part);
      m.drag = moved;
      if (!moved.changed) out.push(t("T108", `${example}: dragging each Grip on the stage changed neither the EFL nor the picture`, "target a surface's radius with the Grip, and trace the lens again when it changes", where));
    }
  }
  // the Controls: each playable one, on a fresh page, against the picture
  const played = playControls(mode, loaded, part);
  m.controls = played;
  const changed = played.filter((c) => c.changed).length;
  if (changed < 2) out.push(t("T110", `${example}: ${changed} of the Controls changed ${viewish(mode) ? "what the view is handed" : "the picture"} when played; the field and the aperture each should`, "trace the rays from the field angle and the aperture the Controls set", where));
  out.push(...runDiagnostics(pg, where));
  if (mode === "render") {
    const run = await renderRun(loaded, where, example, notes);
    out.push(...run.out);
    m.render = run.render;
  }
  const drag = /** @type {any} */ (m.drag);
  notes.push(`${example}: efl ${fmt(m.efl)} (trace ${ref.efl.toFixed(3)}), bfl ${fmt(m.bfl)} (trace ${ref.bfl.toFixed(3)}), ${pictured}, ${grips.length} Grips${drag?.changed ? ` (dragging ${drag.grip} wrote ${drag.to} = ${drag.value}, efl ${fmt(drag.efl[0])} → ${fmt(drag.efl[1])})` : ""}, controls ${played.map((c) => `${c.name}${c.changed ? ` (changed ${viewish(mode) ? "what the view is handed" : "the picture"})` : ""}`).join(", ") || "none"}`);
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

/**
 * Drags enabled Grips as a view does, each on a fresh session, until one changes the EFL or what the view is handed:
 * wb-grip events in the view's frame, a fortieth of the frame's extent each way (a preview at the Grip's point, two
 * moves, a commit).
 * @param {any} loaded @param {any[]} grips  from `handed` @param {string} part
 */
function dragViewUntilChange(loaded, grips, part) {
  const tries = [[1, 0], [-1, 0], [0, 1], [0, -1]];
  for (const g of grips) {
    for (const [fx, fy] of tries) {
      const { session, frames, commits } = drivenSession(loaded);
      try {
        frames(FPS);
        const fresh = handed(session, part).grips.find((/** @type {any} */ x) => x.view === g.view && x.id === g.id && x.index === g.index);
        if (!fresh || fresh.disabled) continue;
        const dx = fx * (fresh.extent.max[0] - fresh.extent.min[0]) / 40, dy = fy * (fresh.extent.max[1] - fresh.extent.min[1]) / 40;
        const before = { efl: numberOutput(session.page.run, part, "efl").value, text: handed(session, part).text };
        /** @param {number} share @param {"preview" | "commit"} phase */
        const send = (share, phase) => session.viewEvent(part, "wb-grip", { grip: fresh.id, index: fresh.index, at: [fresh.at[0] + dx * share, fresh.at[1] + dy * share], phase });
        if (send(0, "preview").length) continue;
        send(0.5, "preview"); frames(2);
        send(1, "preview"); frames(2);
        send(1, "commit");
        frames(FPS / 2);
        const after = { efl: numberOutput(session.page.run, part, "efl").value, text: handed(session, part).text };
        const commit = commits.at(-1) ?? {};
        if (after.efl !== before.efl || after.text !== before.text) return { changed: true, grip: `${g.id}#${g.index}`, view: g.view, to: commit.to, value: commit.value, efl: [before.efl, after.efl] };
      } finally { session.stop(); }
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
 * In view mode "changed" is against a page nobody played, at the same instant: what a view is handed holds the part's
 * whole state, which may change by itself (a clock, a counter). The draw mode compares the picture with itself a
 * second earlier, as the 2026-11-29 run did.
 * @param {Mode} mode @param {any} loaded @param {string} part  the part whose picture is compared
 * @returns {Array<{ name: string, kind: string, changed: boolean, skipped?: string }>}
 */
function playControls(mode, loaded, part) {
  const probe = drivenSession(loaded);
  const list = probe.session.page.controls();
  /** @type {string | null} */
  let unplayed = null;
  if (viewish(mode)) { probe.frames(2 * FPS); unplayed = pictureText(mode, probe.session, part); }
  probe.session.stop();
  return list.map((/** @type {any} */ c) => {
    const record = recordFor(c);
    if (!record) return { name: c.name, kind: c.kind, changed: false, skipped: "a kind the checker does not play" };
    const { session, frames } = drivenSession(loaded);
    frames(FPS);
    const before = pictureText(mode, session, part);
    const refused = session.control(c.name, record, c.to ? { phase: "preview" } : {});
    frames(FPS);
    const changed = pictureText(mode, session, part) !== (unplayed ?? before);
    session.stop();
    return { name: c.name, kind: c.kind, changed, ...(refused.length ? { skipped: refused.map((/** @type {any} */ r) => r.code).join(" ") } : {}) };
  });
}

/**
 * The glue: workbench.js loaded with the package as the page loads a workbench, then played for two seconds.
 * @param {Mode} mode @param {string} dir @param {string} label @param {Record<string, string | Uint8Array>} files @param {string[]} notes @param {Record<string, unknown>} measured
 * @returns {Promise<Diagnostic[]>}
 */
async function playGlue(mode, dir, label, files, notes, measured) {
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
  const names = parts.map((/** @type {any} */ p) => /** @type {string} */ (p.name));
  if (viewish(mode)) {
    const views = placed(session).filter((v) => names.includes(v.part) && session.viewSnapshot(v.part, v.view)).map((v) => `${v.part}.${v.view}`);
    if (!views.length) out.push(t("T113", "the glue places no view of your package after two seconds", `show the lens part, or place its view by handle with .show (docs/kit/compose/README.md, "Layout")`, "workbench.js"));
    const grips = session.page.grips().filter((/** @type {any} */ g) => names.includes(g.part)).length;
    measured.glue = { parts: names, views, grips, controls: session.page.controls().map((/** @type {any} */ c) => c.name) };
    notes.push(`workbench.js: parts ${names.join(", ") || "none"}, views placed ${views.join(", ") || "none"}, ${grips} Grips`);
  } else {
    const s = shown(session.page);
    if (s.ops === 0) out.push(t("T113", "the glue's shown picture is empty after two seconds", "show your package's Draw output", "workbench.js"));
    measured.glue = { parts: names, ops: s.ops, grips: session.grips().length, controls: session.page.controls().map((/** @type {any} */ c) => c.name) };
    notes.push(`workbench.js: parts ${names.join(", ") || "none"}, ${s.ops} ops shown, ${session.grips().length} Grips`);
  }
  out.push(...runDiagnostics(session.page, "workbench.js"));
  if (mode === "render") {
    const run = await renderRun(w, "workbench.js", "workbench.js", notes);
    out.push(...run.out);
    /** @type {any} */ (measured.glue).render = run.render;
  }
  return out;
}

/** @param {Diagnostic[]} out @param {string[]} notes @param {Record<string, unknown>} measured @returns {CheckResult} */
const done = (out, notes, measured) => ({ ok: !out.some((d) => d.severity === "error"), diagnostics: out, notes, measured });
