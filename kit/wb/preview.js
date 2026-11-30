// `wb preview`: one panel view laid out with no browser. Each state its `previews` export names, with that sample
// data, needs no run; a panel with no previews is laid out from the run's first snapshot. Where the boxes go and what
// does not fit is kit/panel's to say, whether the layout is sound kit/view's: this finds the view, picks the states and
// sizes, and prints. A tool's view has no run: its states are its previews' alone, held to what the tool declares.

import { createSession } from "../page/host/session.js";
import { headless } from "../page/host/view-check.js";
import { importPanel, toolPanels } from "../page/host/panel-check.js";
import { withoutRuntime } from "../core/load.js";
import { laidOut, readPreviews, checkTool, PREVIEW_SIZE } from "../view/index.js";
import { inspect, report, picture } from "../panel/index.js";
import { openTarget } from "./target.js";
import { declaredViews } from "./views.js";
import { loadDiagnostic, diagnostic } from "./diagnostic.js";
import { failure } from "./format.js";
import { BadRequest } from "./read.js";

/** @import { Cell, Inspected, Problem, Box, Diagnostic as Mistake } from "../panel/panel.js" */
/** @typedef {import("./diagnostic.js").Diagnostic} Diagnostic */
/** @typedef {{ code: string, message: string, fix: string }} LayoutError  why a layout gave no node, or is not pure */

/**
 * One state laid out. `name` is null for the run's first snapshot. `root`, `diagnostics` (the tree's mistakes) and
 * `problems` are kit/panel's, absent when the layout returned no node; `lines` is the tree and problems as printed.
 * `undrawn` names the tabs past kit/panel's limit of pictures, when pictures were asked for.
 * @typedef {{ name: string | null, size: Cell, clean: boolean, errors: LayoutError[], root?: Box, diagnostics: Mistake[], problems: Problem[], lines: string[], pictures: string[], undrawn?: string[] }} PreviewedState
 */

/**
 * @typedef {object} Previewed
 * @property {string} target
 * @property {string} view  the address previewed (a package folder's view is its name)
 * @property {boolean} built  false: the target did not build, and nothing was previewed
 * @property {Diagnostic[]} diagnostics  the load's, without those a state says itself
 * @property {PreviewedState[]} states
 * @property {Array<{ path: string, png: Uint8Array, problems: number[], cut: boolean }>} files  the pictures a face writes
 */

/** @typedef {{ view: string, state?: string, size?: Cell, png?: string }} PreviewOptions  `png`: the file the picture is named after */

/** A view a target has: its address, and what to import and run it by. `tool`: the tool whose view it is. */
/** @typedef {{ address: string, view: string, part: string | null, pkg: any, decl: any, tool?: any }} Found */

/** The codes of kit/view's check of a tool that no state laid out here says: a send, an act's data, a preview. */
const TOOL_ONLY = ["W005", "W009", "W011"];

/** @param {any} loaded @param {boolean} program  whether the target is composed @returns {Found[]} */
function viewsOf(loaded, program) {
  const tools = toolPanels(loaded).map((v) => ({ address: program ? v.key : v.view, view: v.view, part: null, pkg: v.pkg, decl: v.tool.views[v.view], tool: v.tool }));
  if (program) return [...declaredViews(loaded).map((v) => ({ address: v.address, view: v.view, part: v.part, pkg: v.pkg, decl: v.ui.views[v.view] })), ...tools];
  const pkg = loaded.packages[0];
  if (pkg.loaded.tool) return tools;
  return Object.entries(/** @type {Record<string, any>} */ (pkg.loaded.ui?.views ?? {})).map(([view, decl]) => ({ address: view, view, part: null, pkg, decl }));
}

/** The panel view `asked` names: by its address, or its name where one view has it. @param {Found[]} views @param {string} asked @param {string} target */
function panelNamed(views, asked, target) {
  const panels = views.filter((v) => typeof v.decl.panel === "string").map((v) => v.address);
  const there = `${target}'s panel views: ${panels.join(", ") || "none"}`;
  const exact = views.filter((v) => v.address === asked);
  const named = exact.length ? exact : views.filter((v) => v.view === asked);
  if (!named.length) throw new BadRequest(`there is no view "${asked}"; ${there}`, "give one of them; wb show <target> lists every view");
  const found = named.filter((v) => typeof v.decl.panel === "string");
  if (!found.length) throw new BadRequest(`${named[0].address} is a ${typeof named[0].decl.render === "string" ? "render" : "custom element"} view, and preview takes a panel; ${there}`, "give a panel view");
  if (found.length > 1) throw new BadRequest(`"${asked}" names ${found.length} panel views: ${found.map((v) => v.address).join(", ")}`, "give the whole address");
  return found[0];
}

/**
 * The first snapshot the run hands the view.
 * @param {any} loaded @param {Found} v @param {string} target
 */
function firstSnapshot(loaded, v, target) {
  const remedy = "export previews from the panel's file: export const previews = { <state>: { snapshot: <snapshot> } }";
  const h = headless();
  /** @type {any} */
  let session;
  try {
    session = createSession(loaded, { requestFrame: h.requestFrame });
    session.page.unlock?.();
    session.start();
    h.frames(1);
    const snapshot = session.viewSnapshot(/** @type {string} */ (v.part), v.view);
    if (snapshot) return snapshot;
    throw new Error(`part ${v.part} has no state`);
  } catch (e) {
    throw new BadRequest(`${v.address} has no previews, and ${target} gave no first snapshot: ${e instanceof Error ? e.message : e}`, remedy);
  } finally {
    try { session?.stop(); } catch { /* a session that never started */ }
  }
}

/** The states to lay out: the previews', one of them, or the run's first snapshot. @param {any} loaded @param {Found} v @param {any[]} states @param {boolean} runnable @param {string} target @param {string | undefined} wanted */
function chosen(loaded, v, states, runnable, target, wanted) {
  if (wanted !== undefined) {
    const one = states.filter((s) => s.name === wanted);
    if (!one.length) throw new BadRequest(`${v.address} has no preview state "${wanted}"; its states: ${states.map((s) => s.name).join(", ") || "none"}`, "give one of them, or leave --state out to preview every one");
    return one;
  }
  if (states.length) return states;
  if (!runnable) {
    const example = v.pkg.loaded.examples?.[0];
    throw new BadRequest(`${v.address} has no previews, and ${target} has no run to take a snapshot from`, `give an example of the package or a workbench file${example ? `, such as ${target}/${example}` : ""}; or export previews from the panel's file`);
  }
  return [{ name: null, size: null, snapshot: firstSnapshot(loaded, v, target) }];
}

/** @param {string} address @param {unknown} layout @param {{ name: string | null, size: Cell | null, snapshot: any }} state @param {Cell | undefined} size @returns {{ shown: PreviewedState, inspected: Inspected | null, where: string }} */
function lay(address, layout, state, size) {
  const cell = size ?? state.size ?? PREVIEW_SIZE;
  const where = state.name === null ? `at T = ${state.snapshot.T}` : `for preview ${state.name}`;
  const { node, diagnostics: errors } = laidOut(address, layout, state.snapshot, where);
  /** @type {PreviewedState} */
  const shown = { name: state.name, size: { width: cell.width, height: cell.height }, clean: !errors.length, errors: errors.map(({ code, message, fix }) => ({ code, message, fix })), diagnostics: [], problems: [], lines: [], pictures: [] };
  if (!node) return { shown, inspected: null, where };
  const inspected = inspect(node, cell);
  const { lines, clean } = report(inspected);
  Object.assign(shown, { clean: shown.clean && clean, root: inspected.root, diagnostics: inspected.diagnostics, problems: inspected.problems, lines });
  return { shown, inspected, where };
}

/**
 * Whether the load already said what a state laid out here says again: the same code, where that state is. The load
 * looks at more of the run than a first snapshot, so what it found elsewhere is kept.
 * @param {Diagnostic} d @param {string} file @param {Array<{ shown: PreviewedState, where: string }>} laid
 */
function saidHere(d, file, laid) {
  if (d.file !== file) return false;
  // said of the panel's file itself, and again by readPreviews or by each state
  if (d.code === "W008" || d.code === "W011") return true;
  return laid.some(({ shown, where }) => [...shown.errors, ...shown.diagnostics].some((e) => e.code === d.code)
    && new RegExp(`${where}(?![\\w/-]|\\.\\d)`).test(d.message));
}

/**
 * Each state's pictures, named after `file`: it alone when there is one picture, else with the state (where several are
 * previewed) and the tab (past the first) before `.png`. A name already given, whatever its case, takes a number.
 * @param {Array<{ shown: PreviewedState, inspected: Inspected | null }>} laid @param {string} file
 */
async function pictures(laid, file) {
  const drawn = [];
  for (const { shown, inspected } of laid) {
    if (!inspected) continue;
    for (const p of await picture(inspected)) {
      drawn.push({ shown, p });
      if (p.undrawn.length) shown.undrawn = p.undrawn;
    }
  }
  const stem = file.replace(/\.png$/i, "");
  /** @type {Set<string>} */
  const taken = new Set();
  /** @param {string[]} parts */
  const named = (parts) => {
    let path = `${parts.join("-")}.png`;
    // a file system may not tell case apart
    for (let n = 2; taken.has(path.toLowerCase()); n++) path = `${[...parts, n].join("-")}.png`;
    taken.add(path.toLowerCase());
    return path;
  };
  return drawn.map(({ shown, p }) => {
    const path = drawn.length === 1 ? file : named([stem, ...(laid.length > 1 ? [/** @type {string} */ (shown.name)] : []), ...(p.suffix ? [p.suffix] : [])]);
    shown.pictures.push(path);
    return { path, png: p.png, problems: p.problems, cut: p.cut };
  });
}

/**
 * @param {import("./open.js").Source | import("./target.js").PackageSource} source
 * @param {PreviewOptions} options
 * @param {import("../core/load.js").LoadEnv} env
 * @returns {Promise<Previewed>}
 */
export async function preview(source, options, env) {
  const { loaded, target, roots, program, built } = await openTarget(source, env);
  const diagnostics = loaded.diagnostics.map((d) => loadDiagnostic(d, roots, loaded));
  if (!built) return { target, view: options.view, built, diagnostics, states: [], files: [] };
  const v = panelNamed(viewsOf(loaded, program), options.view, target);
  const root = roots[v.pkg.label] ?? v.pkg.label;
  const file = `${root}/${v.decl.panel.replace(/^\.\//, "")}`;
  /** @param {{ code: string, message: string, fix: string }} d */
  const ours = (d) => diagnostic({ ...d, severity: "error", source: `package ${v.pkg.label}`, ...(v.part === null ? {} : { part: v.part }), view: v.address, file });
  const imported = await importPanel(v.pkg, v.decl.panel, env.importUrl);
  if (!imported.panel) {
    return { target, view: v.address, built, diagnostics: [...diagnostics.filter((d) => !saidHere(d, file, [])), ours({ code: "W008", message: `${v.address}'s panel file ${v.decl.panel} ${imported.why}`, fix: "export function layout(snapshot, ui) { return ui.col({}, <node>); }" })], states: [], files: [] };
  }
  const previews = readPreviews(v.address, imported.panel.previews);
  // previews that cannot be read are said, and then no run stands in for the states they meant to name
  const unread = previews.diagnostics.length > 0 && !previews.states.length && options.state === undefined;
  const runnable = program && withoutRuntime(loaded).length === 0;
  const states = unread ? [] : v.tool && options.state === undefined ? previews.states : chosen(loaded, v, previews.states, runnable, target, options.state);
  const laid = states.map((s) => lay(v.address, imported.panel?.layout, s, options.size));
  const shown = laid.map((l) => l.shown);
  const files = options.png === undefined ? [] : await pictures(laid, options.png);
  if (!v.tool) return { target, view: v.address, built, diagnostics: [...diagnostics.filter((d) => !saidHere(d, file, laid)), ...previews.diagnostics.map(ours)], states: shown, files };
  // what the tool's check says that a state's own rows do not: its previews, the facts they hold and what they send.
  // It replaces what the load said of the file, which is this check and what the states say again
  const held = checkTool({ view: `${v.tool.name}.view.${v.view}`, layout: imported.panel.layout, previews: imported.panel.previews, tool: v.tool }).filter((d) => TOOL_ONLY.includes(d.code));
  return { target, view: v.address, built, diagnostics: [...diagnostics.filter((d) => d.file !== file || !/^[WG]\d/.test(d.code)), ...held.map(ours)], states: shown, files };
}

/** A picture's row. @param {Previewed["files"][number]} f */
const pictureRow = (f) => `picture   ${f.path}${f.problems.length ? `  (${f.problems.length === 1 ? "problem" : "problems"} ${f.problems.join(", ")})` : ""}${f.cut ? "  (cut: too long to draw)" : ""}`;

/** @param {PreviewedState} s @returns {string[]} */
function undrawnRows({ undrawn, pictures: drawn }) {
  if (!undrawn) return [];
  const named = undrawn.length > 4 ? `${undrawn[0]} to ${undrawn[undrawn.length - 1]}` : undrawn.join(", ");
  return [`not drawn ${undrawn.length} ${undrawn.length === 1 ? "tab" : "tabs"}: ${named} (a state gets at most ${drawn.length} pictures; the text above covers every tab)`];
}

/** @param {Previewed} p */
export function formatPreview(p) {
  const blocks = p.states.map((s) => [
    `${p.view} · ${s.name === null ? "first snapshot" : `state ${s.name}`} · ${s.size.width}x${s.size.height}`,
    ...s.errors.flatMap((e) => [`${e.code} ${e.message}`, `  fix: ${e.fix}`]),
    ...s.lines,
    ...p.files.filter((f) => s.pictures.includes(f.path)).map(pictureRow),
    ...undrawnRows(s),
  ].join("\n"));
  const said = p.diagnostics.map((d) => d.text);
  return [...(said.length ? [said.join("\n")] : []), ...blocks].map((b) => `${b}\n`).join("\n");
}

/** @param {Previewed} p @returns {import("./format.js").Envelope} the files' bytes are left out */
export function previewEnvelope(p) {
  const result = { target: p.target, view: p.view, built: p.built, diagnostics: p.diagnostics, states: p.states };
  if (!p.built) return failure("does_not_build", `${p.target} does not build, so nothing was previewed`, "fix the diagnostics listed, then preview it again", result);
  return { ok: true, result, warnings: [] };
}

/** 0: every state fits with no mistake, and the load found no error. 1 otherwise; 4 when it does not build. @param {Previewed} p */
export function previewExit(p) {
  const e = previewEnvelope(p);
  if (!e.ok) return e.error.exit;
  return p.states.some((s) => !s.clean) || p.diagnostics.some((d) => d.severity === "error") ? 1 : 0;
}
