// The view check on a loaded workbench (kit/view's checkRender and checkPanel; leaf X7ckxu): each render view's and
// panel's module is imported as the page imports it, a session with no page behind it runs the workbench for a few
// frames, and every view's `render` or `layout` is called on the snapshots it would be handed. No DOM: the frames come
// from a manual source. A workbench with neither kind of view is not run here at all. A tool's views need no run:
// their previews are checked first (panel-check.js).

import { createSession } from "./session.js";
import { checkRender, declaredOf } from "../../view/index.js";
import { elementModulePath } from "../../package/index.js";
import { panelViews, loadPanels, checkPanelPreviews, checkPanelView, toolDiagnostics } from "./panel-check.js";

/** @typedef {import("../../view/check.js").ViewDiagnostic} ViewDiagnostic */
/** @typedef {{ part: string, view: string, key: string, pkg: any, ui: any, module: string }} RenderView */

/**
 * The render views of a loaded workbench: every view of every part's UI that declares `render`.
 * @param {any} loaded @returns {RenderView[]}
 */
export function renderViews(loaded) {
  /** @type {RenderView[]} */
  const found = [];
  for (const part of /** @type {any[]} */ (loaded.composed?.parts ?? [])) {
    const pkg = loaded.packages.find((/** @type {any} */ p) => p.name === part.dialect);
    const ui = pkg?.loaded?.ui;
    for (const [view, v] of Object.entries(/** @type {Record<string, any>} */ (ui?.views ?? {}))) {
      if (typeof v.render === "string") found.push({ part: part.name, view, key: `${part.name}.view.${view}`, pkg, ui, module: v.render });
    }
  }
  return found;
}

/**
 * Imports each render view's module and takes its `render` export, keyed `<part>.view.<view>`. A module that does
 * not load, or exports no render function, is W008.
 * @param {any} loaded @param {(url: string) => Promise<any>} importModule
 * @returns {Promise<{ renders: Record<string, (snapshot: any) => unknown>, diagnostics: Array<ViewDiagnostic & { view: RenderView }> }>}
 */
export async function loadRenders(loaded, importModule) {
  /** @type {Record<string, (snapshot: any) => unknown>} */
  const renders = {};
  /** @type {Array<ViewDiagnostic & { view: RenderView }>} */
  const diagnostics = [];
  for (const v of renderViews(loaded)) {
    const no = (/** @type {string} */ why) => { diagnostics.push({ code: "W008", severity: "error", message: `${v.key}'s render file ${v.module} ${why}`, fix: "export function render(snapshot) { return `<markup>`; }", view: v }); };
    const { path } = elementModulePath(v.pkg.files, v.module);
    const url = path === null ? null : v.pkg.urls?.get(path) ?? null;
    if (!url) { no("is not a module the package holds"); continue; }
    try {
      const mod = await importModule(url);
      if (typeof mod?.render === "function") renders[v.key] = mod.render; else no("exports no render function");
    } catch (e) { no(`did not load: ${e instanceof Error ? e.message : e}`); }
  }
  return { renders, diagnostics };
}

/** A frame source a caller ticks by hand: all a session with no page behind it needs. */
export function headless() {
  /** @type {Array<(ms: number) => void>} */
  const waiting = [];
  let ms = 0;
  return {
    requestFrame: (/** @type {(ms: number) => void} */ cb) => { waiting.push(cb); return waiting.length; },
    /** Runs `n` display frames, 16 ms apart. @param {number} [n] */
    frames(n = 1) { for (let i = 0; i < n; i++) { const cb = waiting.shift(); if (!cb) return; cb(ms); ms += 16; } },
    /** The time of the next frame, in the device's milliseconds. */
    get ms() { return ms; },
  };
}

/**
 * The render check of one view on one snapshot of a live session: what its gestures send is judged by the session
 * itself (`viewJudge`, what `viewEvent` would refuse, with no effect), so the check holds no rule of the host's. It
 * answers for the events kit/view builds and the run as it stands at this snapshot, no further (kit/view/check.js).
 * @param {any} session @param {RenderView} v @param {unknown} render @param {any} snapshot
 * @param {Set<string>} [said]  the problems already said, kept by a caller that checks many snapshots (checkRender's)
 * @returns {ViewDiagnostic[]}
 */
export function checkView(session, v, render, snapshot, said) {
  const judge = (/** @type {string} */ type, /** @type {any} */ detail) => session.viewJudge(v.part, type, detail, v.view);
  return checkRender({ view: v.key, render, snapshots: [snapshot], declared: declaredOf(v.ui, session.recordOf(v.part), judge), ...(said ? { said } : {}) });
}

/** How many frames of the run the load-time check looks at: the first, and the first steps of a tick part. */
const LOAD_FRAMES = 4;

/**
 * The view check as a workbench loads: W codes for each render view and panel (and a panel's G codes), on the
 * snapshots of the run's first frames; a panel's previews are laid out too. Empty for a workbench with neither kind of
 * view (nothing is imported or run), and for one that did not build. Every loaded tool's previews are checked too,
 * which needs no run: `"tools"` asks for those alone, for a build that cannot be run.
 * @param {any} loaded @param {(url: string) => Promise<any>} importModule @param {import("../../core/load.js").CheckScope} [scope]
 * @returns {Promise<Array<import("../../core/load.js").CheckFinding>>}
 */
export async function renderDiagnostics(loaded, importModule, scope = "all") {
  if (!loaded.composed) return [];
  const tools = await toolDiagnostics(loaded, importModule);
  const views = renderViews(loaded);
  const layouts = panelViews(loaded);
  if (scope === "tools" || (!views.length && !layouts.length)) return tools;
  const { renders, diagnostics } = await loadRenders(loaded, importModule);
  const { panels, diagnostics: unloaded } = await loadPanels(loaded, importModule);
  diagnostics.push(...unloaded);
  const h = headless();
  /** @type {any} */
  let session;
  try { session = createSession(loaded, { requestFrame: h.requestFrame }); session.page.unlock?.(); session.start(); } catch { return [...tools, ...diagnostics]; }
  // each snapshot is checked while the run is where the snapshot is: what a gesture sends is judged by the session
  // (viewJudge), for the record in force and the state then. One problem on every frame is said once.
  /** @type {Set<string>} */
  const said = new Set();
  /** Runs one view's check and lists what it finds. @param {any} v @param {() => any[]} check */
  const list = (v, check) => {
    // a check that throws is listed, never swallowed: a view nobody could check must not read as one that passed
    try { for (const d of check()) diagnostics.push({ ...d, view: v }); } catch (e) {
      const key = `${v.key} threw`;
      if (!said.has(key)) diagnostics.push({ code: "W010", severity: "error", message: `${v.key} could not be checked: the render check threw: ${e instanceof Error ? e.message : e}`, fix: "this is a fault in the kit or the host, not in the view: report it with this message", view: v });
      said.add(key);
    }
  };
  for (const v of layouts) if (Object.hasOwn(panels, v.key)) list(v, () => checkPanelPreviews(session, v, panels[v.key], said));
  const checks = [
    ...views.filter((v) => Object.hasOwn(renders, v.key)).map((v) => ({ v, run: (/** @type {any} */ s) => checkView(session, v, renders[v.key], s, said) })),
    ...layouts.filter((v) => Object.hasOwn(panels, v.key)).map((v) => ({ v, run: (/** @type {any} */ s) => checkPanelView(session, v, panels[v.key], s, said) })),
  ];
  frames: for (let i = 0; i < LOAD_FRAMES; i++) {
    // a run that throws here says so on the page; the views are checked on what was reached
    try { h.frames(1); } catch { break; }
    for (const { v, run } of checks) {
      /** @type {any} */
      let s;
      try { s = session.viewSnapshot(v.part, v.view); } catch { break frames; }
      if (s) list(v, () => run(s));
    }
  }
  try { session.stop(); } catch { /* stopping a session that never started */ }
  return [...tools, ...diagnostics];
}
