// A play's views: each declared view of each part is handed its snapshots by the page's own feed (kit/page/host's
// view-feed.js) as the instant changes. A render view and a panel are run and judged by the view check (kit/view); a
// custom element needs a DOM, so only what it would be handed is built (its reads, H016).

import { createViewFeed } from "../page/host/view-feed.js";
import { loadRenders, checkView } from "../page/host/view-check.js";
import { loadPanels, checkPanelPreviews, checkPanelView } from "../page/host/panel-check.js";
import { diagnostic } from "./diagnostic.js";

/** @typedef {import("./diagnostic.js").Diagnostic} Diagnostic */
/** @typedef {"render" | "panel" | "element"} ViewKind */
/** @typedef {{ address: string, kind: ViewKind, checked: boolean, why?: string }} ViewState */

/** @param {unknown} e */
const messageOf = (e) => (e instanceof Error ? e.message : String(e));

/**
 * A message with its instant left out, so one fault found at two instants is one. A view check says "T = <instant>", and
 * the host's refusal of a send, which that message quotes, says "<kind> input at <instant>".
 * @param {Diagnostic} d
 */
const sameFault = (d) => `${d.code} ${d.file ?? ""} ${d.message.replace(/(T = |\binput at )[\d./]+/g, "$1?")}`;

/** @param {any} loaded */
export function declaredViews(loaded) {
  return /** @type {any[]} */ (loaded.composed.parts).flatMap((part) => {
    const pkg = loaded.packages.find((/** @type {any} */ p) => p.name === part.dialect);
    const ui = pkg?.loaded.ui;
    return Object.entries(/** @type {Record<string, any>} */ (ui?.views ?? {})).map(([view, decl]) => ({
      part: /** @type {string} */ (part.name), view, address: `${part.name}.view.${view}`, pkg, ui,
      kind: /** @type {ViewKind} */ (typeof decl.render === "string" ? "render" : typeof decl.panel === "string" ? "panel" : "element"),
      module: /** @type {string | null} */ (decl.render ?? decl.panel ?? null),
    }));
  });
}

/**
 * @param {import("../core/load.js").Loaded} loaded
 * @param {any} session  kit/page/host's session on it
 * @param {{ env: import("../core/load.js").LoadEnv, roots: Record<string, string>, said: Diagnostic[] }} o
 *   `said`: what the load already reported, which the play does not say again
 */
export async function watchViews(loaded, session, { env, roots, said }) {
  const views = declaredViews(loaded);
  const { renders, diagnostics: unrendered } = await loadRenders(loaded, env.importUrl);
  const { panels, diagnostics: unlaid } = await loadPanels(loaded, env.importUrl);
  const known = new Set(said.map(sameFault));
  /** @type {Diagnostic[]} */
  const found = [];
  /** @param {Diagnostic} d */
  const add = (d) => { const key = sameFault(d); if (!known.has(key)) { known.add(key); found.push(d); } };
  /** @param {any} v @param {{ code: string, severity: "error" | "warning", message: string, fix?: string }} w */
  const addRender = (v, w) => {
    const root = roots[v.pkg.label] ?? v.pkg.label;
    add(diagnostic({ code: w.code, severity: w.severity, source: `package ${v.pkg.label}`, part: v.part, view: v.address ?? v.key, file: `${root}/${v.module.replace(/^\.\//, "")}`, message: w.message, fix: w.fix }));
  };
  for (const d of [...unrendered, ...unlaid]) addRender(d.view, d);

  /** Each view that was handed a snapshot, and each whose snapshot failed. */
  const handed = new Set(), failed = new Set();
  /** The view check's own record of what it said, so a fault on every frame is said once. @type {Set<string>} */
  const checked = new Set();
  /** Runs one view's check and adds what it finds. @param {ReturnType<typeof declaredViews>[number]} v @param {() => Array<{ code: string, severity: "error" | "warning", message: string, fix?: string }>} check */
  const list = (v, check) => {
    try { for (const d of check()) addRender(v, d); } catch (e) {
      addRender(v, { code: "W010", severity: "error", message: `${v.address} could not be checked: the render check threw: ${messageOf(e)}`, fix: "this is a fault in the kit or the host, not in the view: report it with this message" });
    }
  };
  /** A view's module as the check takes it: the name the page's check gives it, and its file. @param {ReturnType<typeof declaredViews>[number]} v */
  const named = (v) => ({ ...v, key: v.address, module: /** @type {string} */ (v.module) });
  for (const v of views) if (v.kind === "panel" && Object.hasOwn(panels, v.address)) list(v, () => checkPanelPreviews(session, named(v), panels[v.address], checked));
  // one feed a view, so a delivery and a failure know whose they are
  const feeds = views.map((v) => createViewFeed({
    session, views: [v],
    deliver: (_view, snapshot) => {
      handed.add(v.address);
      if (Object.hasOwn(renders, v.address)) list(v, () => checkView(session, named(v), renders[v.address], snapshot, checked));
      if (Object.hasOwn(panels, v.address)) list(v, () => checkPanelView(session, named(v), panels[v.address], snapshot, checked));
    },
    report: (r) => { failed.add(v.address); add(diagnostic({ ...r, source: "page", part: v.part, view: v.address })); },
  }));

  return {
    /** Once a display frame, as the page's host calls it. */
    flush() { for (const feed of feeds) feed.flush(); },
    /** What the views said during the play. */
    diagnostics: found,
    /** Each view, and whether it ran. @returns {ViewState[]} */
    states: () => views.map((v) => {
      const head = { address: v.address, kind: v.kind };
      const why = v.kind === "element" ? "custom element: only a browser runs it"
        : !Object.hasOwn(v.kind === "panel" ? panels : renders, v.address) ? `its ${v.kind} file did not load`
        : failed.has(v.address) ? "its snapshot could not be built"
        : !handed.has(v.address) ? "it had no snapshot: its part has no state" : null;
      return why === null ? { ...head, checked: true } : { ...head, checked: false, why };
    }),
  };
}
