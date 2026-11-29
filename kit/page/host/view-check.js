// The render check on a loaded workbench (kit/view's checkRender; leaf X7ckxu): each render view's module is imported
// as the page imports it, a session with no page behind it runs the workbench for a few frames, and every view's
// `render` is called on the snapshots it would be handed. No DOM: the frames come from a manual source and the canvas
// context does nothing. A workbench with no render view is not run here at all.

import { createSession } from "./session.js";
import { checkRender, declaredOf } from "../../view/index.js";
import { elementModulePath } from "../../package/index.js";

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

/** A frame source a caller ticks by hand, and a canvas context that does nothing: a session with no page behind it. */
export function headless() {
  /** @type {Array<(ms: number) => void>} */
  const waiting = [];
  let ms = 0;
  const context = new Proxy({ canvas: { width: 1, height: 1 } }, { get: (t, k) => (k in t ? /** @type {any} */ (t)[k] : () => (k === "measureText" ? { width: 0 } : undefined)) });
  return {
    context,
    requestFrame: (/** @type {(ms: number) => void} */ cb) => { waiting.push(cb); return waiting.length; },
    /** Runs `n` display frames, 16 ms apart. @param {number} [n] */
    frames(n = 1) { for (let i = 0; i < n; i++) { const cb = waiting.shift(); if (!cb) return; cb(ms); ms += 16; } },
    /** The time of the next frame, in the device's milliseconds. */
    get ms() { return ms; },
  };
}

/** How many frames of the run the load-time check looks at: the first, and the first steps of a tick part. */
const LOAD_FRAMES = 4;

/**
 * The render check as a workbench loads: W codes for each render view, on the snapshots of the run's first frames.
 * Empty for a workbench with no render view (nothing is imported or run), and for one that did not build.
 * @param {any} loaded @param {(url: string) => Promise<any>} importModule
 * @returns {Promise<Array<ViewDiagnostic & { view: RenderView }>>}
 */
export async function renderDiagnostics(loaded, importModule) {
  const views = renderViews(loaded);
  if (!views.length || !loaded.composed) return [];
  const { renders, diagnostics } = await loadRenders(loaded, importModule);
  const h = headless();
  /** @type {any} */
  let session;
  try { session = createSession(loaded, { context: h.context, requestFrame: h.requestFrame }); session.page.unlock?.(); session.start(); } catch { return diagnostics; }
  /** @type {Map<string, any[]>} */
  const snapshots = new Map(views.map((v) => [v.key, []]));
  try {
    for (let i = 0; i < LOAD_FRAMES; i++) {
      h.frames(1);
      for (const v of views) { const s = session.viewSnapshot(v.part, v.view); if (s) snapshots.get(v.key)?.push(s); }
    }
  } catch { /* a run that throws here says so on the page; the views are checked on what was reached */ }
  try { session.stop(); } catch { /* stopping a session that never started */ }
  for (const v of views) {
    if (!Object.hasOwn(renders, v.key)) continue;
    const found = checkRender({ view: v.key, render: renders[v.key], snapshots: snapshots.get(v.key) ?? [], declared: declaredOf(v.ui, session.recordOf(v.part)) });
    diagnostics.push(...found.map((d) => ({ ...d, view: v })));
  }
  return diagnostics;
}
