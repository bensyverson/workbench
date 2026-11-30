// A workbench file's text before it runs: its imports checked (it may import "kit/workbench" and its packages by their
// names, and nothing else) and given the URLs the host made, and every handle it tests or compares reported (S301,
// kit/define's scan: no running code can notice a test of an object). Importing and running it are load.js's.

import { scanImports } from "../../package/index.js";
import { replaceSpecifiers } from "../../package/rewrite.js";
import { scanHandleTests } from "../../define/index.js";

/** The specifier every workbench file may import besides its packages' names. */
export const WORKBENCH_SPECIFIER = "kit/workbench";

/**
 * The text with each import's specifier replaced by its module's URL (code keeps its line and column), or null with
 * what refuses it: K007 for an import it may not make or a text that does not parse, S301 for each handle tested.
 * @param {string} text @param {Record<string, string>} urls  a URL for `kit/workbench` and for each package's name (its Grammar module's)
 * @param {string} path  how diagnostics name the file
 * @returns {{ text: string | null, diagnostics: Array<ReturnType<typeof scanImports>["diagnostics"][number] | ReturnType<typeof scanHandleTests>[number]> }}
 */
export function rewriteWorkbenchFile(text, urls, path) {
  const names = Object.keys(urls);
  const scanned = scanImports(path, text, [], { bare: names, who: "a workbench file" });
  /** @type {ReturnType<typeof scanHandleTests>} */
  let tested = [];
  // a text that does not parse is scanImports' K007
  try { tested = scanHandleTests(text, path); } catch (e) { if (!scanned.diagnostics.length) throw e; }
  if (scanned.diagnostics.length || tested.length) return { text: null, diagnostics: [...scanned.diagnostics, ...tested] };
  const specifiers = scanned.imports.map((i) => ({ start: i.start, end: i.end, url: urls[/** @type {string} */ (i.resolved)] }));
  return { text: specifiers.length ? replaceSpecifiers(text, specifiers) : text, diagnostics: [] };
}
