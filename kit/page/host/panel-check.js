// A loaded workbench's panel views for the load check (view-check.js): each panel's module is imported as the page
// imports a view's, its previews are laid out, and its layout is checked on a run's snapshots, its sends judged by the
// session itself. A loaded tool's views are panels with no run, checked over their previews alone. The check is
// kit/view's (panel-check.js); this only finds the panels and hands it what they declare.

import { checkPanel, checkPreviews, checkTool, declaredOf } from "../../view/index.js";
import { elementModulePath } from "../../package/index.js";

/** @typedef {{ code: string, severity: "error", message: string, fix: string }} Finding */
/** @typedef {{ part: string, view: string, key: string, pkg: any, ui: any, module: string }} PanelView */
/** A panel's module: its `layout` and the `previews` it names, each as exported. @typedef {{ layout: unknown, previews: unknown }} PanelModule */

/**
 * The panel views of a loaded workbench: every view of every part's UI that declares `panel`.
 * @param {any} loaded @returns {PanelView[]}
 */
export function panelViews(loaded) {
  /** @type {PanelView[]} */
  const found = [];
  for (const part of /** @type {any[]} */ (loaded.composed?.parts ?? [])) {
    const pkg = loaded.packages.find((/** @type {any} */ p) => p.name === part.dialect);
    const ui = pkg?.loaded?.ui;
    for (const [view, v] of Object.entries(/** @type {Record<string, any>} */ (ui?.views ?? {}))) {
      if (typeof v.panel === "string") found.push({ part: part.name, view, key: `${part.name}.view.${view}`, pkg, ui, module: v.panel });
    }
  }
  return found;
}

/** @typedef {{ view: string, key: string, pkg: any, tool: any, module: string }} ToolPanel */

/**
 * The views of every loaded tool package, placed or not: a tool's previews are its own.
 * @param {any} loaded @returns {ToolPanel[]}
 */
export function toolPanels(loaded) {
  return loaded.packages.flatMap((/** @type {any} */ pkg) => {
    const tool = pkg.loaded?.tool;
    return Object.entries(/** @type {Record<string, any>} */ (tool?.views ?? {})).map(([view, v]) => ({ view, key: `${tool.name}.view.${view}`, pkg, tool, module: v.panel }));
  });
}

/** @param {string} key @param {string} module @param {string} why @returns {Finding} */
const unloadable = (key, module, why) => ({ code: "W008", severity: "error", message: `${key}'s panel file ${module} ${why}`, fix: "export function layout(snapshot, ui) { return ui.col({}, <node>); }" });

/**
 * Each tool view's previews, checked (kit/view's checkTool); one whose module does not load is W008.
 * @param {any} loaded @param {(url: string) => Promise<any>} importModule
 * @returns {Promise<Array<Finding & { view: ToolPanel }>>}
 */
export async function toolDiagnostics(loaded, importModule) {
  /** @type {Array<Finding & { view: ToolPanel }>} */
  const found = [];
  /** @type {Set<string>} */
  const said = new Set();
  for (const v of toolPanels(loaded)) {
    const { panel, why } = await importPanel(v.pkg, v.module, importModule);
    if (!panel) found.push({ ...unloadable(v.key, v.module, why), view: v });
    else for (const d of checkTool({ view: v.key, layout: panel.layout, previews: panel.previews, tool: v.tool, said })) found.push({ ...d, view: v });
  }
  return found;
}

/**
 * One panel's module, imported as the page imports a view's; or why there is none.
 * @param {any} pkg  the loader's HostPackage @param {string} module  as the UI names it @param {(url: string) => Promise<any>} importModule
 * @returns {Promise<{ panel: PanelModule, why?: undefined } | { panel?: undefined, why: string }>}
 */
export async function importPanel(pkg, module, importModule) {
  const { path } = elementModulePath(pkg.files, module);
  const url = path === null ? null : pkg.urls?.get(path) ?? null;
  if (!url) return { why: "is not a module the package holds" };
  try {
    const mod = await importModule(url);
    return { panel: { layout: mod?.layout, previews: mod?.previews } };
  } catch (e) { return { why: `did not load: ${e instanceof Error ? e.message : e}` }; }
}

/**
 * Imports each panel's module, keyed `<part>.view.<view>`. One that does not load is W008.
 * @param {any} loaded @param {(url: string) => Promise<any>} importModule
 * @returns {Promise<{ panels: Record<string, PanelModule>, diagnostics: Array<Finding & { view: PanelView }> }>}
 */
export async function loadPanels(loaded, importModule) {
  /** @type {Record<string, PanelModule>} */
  const panels = {};
  /** @type {Array<Finding & { view: PanelView }>} */
  const diagnostics = [];
  for (const v of panelViews(loaded)) {
    const { panel, why } = await importPanel(v.pkg, v.module, importModule);
    if (panel) panels[v.key] = panel;
    else diagnostics.push({ ...unloadable(v.key, v.module, why), view: v });
  }
  return { panels, diagnostics };
}

/** What a part declares that a send may name, with the session's judge of what it sends. @param {any} session @param {PanelView} v */
const declared = (session, v) => declaredOf(v.ui, session.recordOf(v.part), (type, detail) => session.viewJudge(v.part, type, detail, v.view));

/**
 * A panel's previews, laid out and their names checked: they need no run beyond the part's record.
 * @param {any} session @param {PanelView} v @param {PanelModule} panel @param {Set<string>} said
 * @returns {Finding[]}
 */
export function checkPanelPreviews(session, v, panel, said) {
  return checkPreviews({ view: v.key, layout: panel.layout, previews: panel.previews, declared: declared(session, v), said });
}

/**
 * One panel on one snapshot of a live session, its sends judged for the run as it stands.
 * @param {any} session @param {PanelView} v @param {PanelModule} panel @param {any} snapshot @param {Set<string>} [said]
 * @returns {Finding[]}
 */
export function checkPanelView(session, v, panel, snapshot, said) {
  return checkPanel({ view: v.key, layout: panel.layout, snapshot, declared: declared(session, v), ...(said ? { said } : {}) });
}
