// What the glue's page tree must hold for a docked page, read from the composed record's `layout` (kit/workbench's
// record.md): tabs that hold two views of the package, a split, and a Controls panel. No view's drawing is judged here.

/**
 * @typedef {{ tabsOfViews: number, split: boolean, controls: boolean, views: string[] }} Dock
 * `tabsOfViews` is the most package views any one tabs node holds directly.
 */

/**
 * @param {any} layout  `composed.layout`, or null
 * @param {Set<string>} parts  the parts of the package under test
 * @param {(part: string, view: string) => boolean} isPanel  whether the part's view is a declared panel
 * @returns {Dock}
 */
export function dockOf(layout, parts, isPanel) {
  /** @type {Dock} */
  const dock = { tabsOfViews: 0, split: false, controls: false, views: [] };
  /** @param {any} node */
  const walk = (node) => {
    if (!node || typeof node !== "object") return;
    if (node.kind === "view" && parts.has(node.part)) {
      dock.views.push(`${node.part}.${node.view}`);
      if (isPanel(node.part, node.view)) dock.controls = true;
    }
    if (node.kind === "generated" && node.name === "controls") dock.controls = true;
    if (node.kind === "split") dock.split = true;
    if (node.kind === "tabs") {
      const n = (node.items ?? []).filter((/** @type {any} */ i) => i?.kind === "view" && parts.has(i.part)).length;
      dock.tabsOfViews = Math.max(dock.tabsOfViews, n);
    }
    for (const item of node.items ?? []) walk(item);
  };
  walk(layout);
  return dock;
}
