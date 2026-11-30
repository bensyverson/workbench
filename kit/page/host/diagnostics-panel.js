// The page's diagnostics panel: kit/core's one list, drawn. Tested over a stand-in DOM; main.js only calls it, when the
// Core says the list differs.

import { fill } from "./dom.js";
import { diagnosticsView } from "./views.js";

/** @import { ListedDiagnostic } from "../../core/types.js" */

/**
 * @param {(id: string) => any} $  the page's element by id (`#diag`, `#diag-count`)
 * @param {ListedDiagnostic[]} all
 */
export function drawDiagnostics($, all) {
  const count = $("diag-count");
  count.textContent = String(all.length);
  count.className = all.some((d) => d.severity === "error") ? "tag bad" : "tag";
  fill($("diag"), diagnosticsView(all));
}
