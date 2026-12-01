// The kit page's views as the dock's: which elements of index.html are views, what each is called, and the arrangement
// before a person has made one. The dock (dock.js) and its model know no view by name; this is the page's wish list.

import { createDock } from "./dock.js";
import { safeStorage } from "./dock-store.js";
import { layoutOf, split, tile } from "./dock-model.js";

/** @import { DockLayout } from "./dock-model.js" */

/** The views' ids. `workbench` is the workbench's own layout of views (or its text), whatever the workbench is. */
export const VIEWS = Object.freeze({ workbench: "workbench", run: "run", parts: "parts", diagnostics: "diagnostics", editor: "editor", ask: "ask" });

/** What the arrangement is stored under: the page's own, apart from any other page on the same origin. */
export const STORAGE_KEY = "workbench-kit.page.dock.v1";

/** The window width at and under which the views are one column. */
export const NARROW = "(max-width: 900px)";

/**
 * The arrangement before a person has made one: the workbench large on the left, the run's panes as tabs in a column
 * beside it, and Ask in a tile on the right. A view that does not exist (no `sample`, no Ask) is left out.
 * @param {string[]} known @returns {DockLayout}
 */
export function defaultLayout(known) {
  const columns = [
    { views: [VIEWS.workbench], share: 0.5 },
    { views: [VIEWS.run, VIEWS.parts, VIEWS.diagnostics, VIEWS.editor], share: 0.27 },
    { views: [VIEWS.ask], share: 0.23 },
  ].map((c) => ({ ...c, views: c.views.filter((id) => known.includes(id)) })).filter((c) => c.views.length);
  if (columns.length < 2) return layoutOf(columns.length ? tile(columns[0].views) : null);
  return layoutOf(split("row", columns.map((c) => tile(c.views)), columns.map((c) => c.share)));
}

/**
 * The page's dock: every pane of index.html as a view, in `#dock`.
 * @param {{ $: (id: string) => any, name: () => string | null, storage?: any, narrow?: any }} o
 *   `name`: the open workbench's name, which its view is called; `storage`, `narrow` as in createDock (a browser's by default)
 */
export function createHostDock({ $, name, storage = safeStorage(), narrow = typeof matchMedia === "function" ? matchMedia(NARROW) : null }) {
  const diag = () => { const n = $("diag-count"); return n.textContent && n.textContent !== "0" ? { text: n.textContent, bad: String(n.className).includes("bad") } : null; };
  return createDock({
    root: $("dock"), stash: $("dock-stash"), storage, key: STORAGE_KEY, narrow, defaults: defaultLayout,
    views: [
      { id: VIEWS.workbench, title: () => name() || "Workbench", el: $("view-workbench"), scroll: "self", about: "the workbench's own views" },
      { id: VIEWS.run, title: "Run", el: $("view-run"), about: "pause, step, controls, presets and why" },
      { id: VIEWS.parts, title: "Parts", el: $("view-parts"), about: "each part's tiles, params, traces and state" },
      { id: VIEWS.diagnostics, title: "Diagnostics", el: $("view-diagnostics"), badge: diag, about: "what the build and the run say is wrong" },
      { id: VIEWS.editor, title: "Editor", el: $("view-editor"), scroll: "self", about: "the workbench file's text" },
    ],
  });
}

/** The Ask view, which joins the dock when the page has something to ask with. @param {(id: string) => any} $ */
export const askView = ($) => ({ id: VIEWS.ask, title: "Ask", el: $("view-ask"), scroll: /** @type {const} */ ("self"), about: "ask Claude to change this workbench" });
