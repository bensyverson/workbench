// What run.js measures, and how its run ends.

/** @typedef {{ name: string, path: string, preset?: string }} Entry  an entry of examples/gallery/gallery.json */

/**
 * One composition per folder of views: the gallery's entries (a package's later presets add no view), then each other
 * folder of examples/gallery with a workbench file, unless an entry already shows something inside it.
 * @param {Entry[]} entries @param {string[]} folders  those of examples/gallery
 * @param {(path: string) => boolean} hasWorkbench  whether a folder, from the repo root, holds a workbench file
 * @returns {{ name: string, query: string }[]}
 */
export function compositions(entries, folders, hasWorkbench) {
  /** @type {{ name: string, query: string }[]} */
  const found = [];
  const seen = new Set();
  for (const e of entries) {
    if (seen.has(e.path)) continue;
    seen.add(e.path);
    found.push({ name: e.name, query: e.preset ? `?packages=/${e.path}/&preset=${e.preset}` : `?workbench=/${e.path}/workbench.js` });
  }
  for (const folder of folders) {
    const path = `examples/gallery/${folder}`;
    const shown = [...seen].some((p) => p === path || p.startsWith(`${path}/`));
    if (!shown && hasWorkbench(path)) found.push({ name: folder, query: `?workbench=/${path}/workbench.js` });
  }
  return found;
}

/**
 * The run's exit code: 1 when a composition could not be measured, or none was. What is found low is the report.
 * @param {ReadonlyArray<object>} results @returns {0 | 1}
 */
export const exitCode = (results) => (!results.length || results.some((r) => "error" in r) ? 1 : 0);
