// A play's views: each declared view of each part is handed its snapshots by the page's own feed (kit/page/host's
// view-feed.js) as the instant changes. A render view is run and judged by the render check (kit/view); a custom
// element needs a DOM, so only what it would be handed is built (its reads, H016).

import { createViewFeed } from "../page/host/view-feed.js";
import { loadRenders, checkView } from "../page/host/view-check.js";
import { diagnostic } from "./diagnostic.js";

/** @typedef {import("./diagnostic.js").Diagnostic} Diagnostic */
/** @typedef {{ address: string, kind: "render" | "element", checked: boolean, why?: string }} ViewState */

/** @param {unknown} e */
const messageOf = (e) => (e instanceof Error ? e.message : String(e));

/** A message with its instant left out, so one fault found at two instants is one. @param {Diagnostic} d */
const sameFault = (d) => `${d.code} ${d.file ?? ""} ${d.message.replace(/T = [\d./]+/g, "T = ?")}`;

/** @param {any} loaded */
export function declaredViews(loaded) {
  return /** @type {any[]} */ (loaded.composed.parts).flatMap((part) => {
    const pkg = loaded.packages.find((/** @type {any} */ p) => p.name === part.dialect);
    const ui = pkg?.loaded.ui;
    return Object.entries(/** @type {Record<string, any>} */ (ui?.views ?? {})).map(([view, decl]) => ({
      part: /** @type {string} */ (part.name), view, address: `${part.name}.view.${view}`, pkg, ui,
      module: typeof decl.render === "string" ? decl.render : null,
    }));
  });
}

/**
 * @param {import("../page/host/load.js").Loaded} loaded
 * @param {any} session  kit/page/host's session on it
 * @param {{ env: import("../page/host/load.js").LoadEnv, roots: Record<string, string>, said: Diagnostic[] }} o
 *   `said`: what the load already reported, which the play does not say again
 */
export async function watchViews(loaded, session, { env, roots, said }) {
  const views = declaredViews(loaded);
  const { renders, diagnostics: unloaded } = await loadRenders(loaded, env.importUrl);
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
  for (const d of unloaded) addRender(d.view, d);

  /** Each view that was handed a snapshot, and each whose snapshot failed. */
  const handed = new Set(), failed = new Set();
  /** The render check's own record of what it said, so a fault on every frame is said once. @type {Set<string>} */
  const checked = new Set();
  // one feed a view, so a delivery and a failure know whose they are
  const feeds = views.map((v) => createViewFeed({
    session, views: [v],
    deliver: (_view, snapshot) => {
      handed.add(v.address);
      if (v.module === null || !Object.hasOwn(renders, v.address)) return;
      try {
        for (const d of checkView(session, { ...v, key: v.address, module: v.module }, renders[v.address], snapshot, checked)) addRender(v, d);
      } catch (e) {
        addRender(v, { code: "W010", severity: "error", message: `${v.address} could not be checked: the render check threw: ${messageOf(e)}`, fix: "this is a fault in the kit or the host, not in the view: report it with this message" });
      }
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
      const head = { address: v.address, kind: /** @type {ViewState["kind"]} */ (v.module === null ? "element" : "render") };
      const why = v.module === null ? "custom element: only a browser runs it"
        : !Object.hasOwn(renders, v.address) ? "its render file did not load"
        : failed.has(v.address) ? "its snapshot could not be built"
        : !handed.has(v.address) ? "it had no snapshot: its part has no state" : null;
      return why === null ? { ...head, checked: true } : { ...head, checked: false, why };
    }),
  };
}
