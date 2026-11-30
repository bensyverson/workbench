// The page's diagnostics panel: kit/core's one list, filled from what the host holds and drawn when it differs.
// Tested over a stand-in DOM; main.js only calls it.

import { createDiagnostics, runDiagnostics, testDiagnostics } from "../../core/diagnostics.js";
import { fill } from "./dom.js";
import { diagnosticsView } from "./views.js";

/** @import { ListedDiagnostic, ListedStatus } from "../../core/types.js" */

/**
 * @param {{
 *   $: (id: string) => any,
 *   load: () => ListedDiagnostic[] | undefined,
 *   tests: () => ReadonlyArray<{ diagnostics: readonly any[] }>,
 *   status: () => ListedStatus | undefined,
 * }} o  `$` is the page's element by id (`#diag`, `#diag-count`); the rest read what the host holds now: the load's
 *   list (undefined when nothing is loaded), the package tests' last results and the run's status
 */
export function createDiagnosticsPanel(o) {
  const diagnostics = createDiagnostics();
  diagnostics.subscribe((all) => {
    const count = o.$("diag-count");
    count.textContent = String(all.length);
    count.className = all.some((d) => d.severity === "error") ? "tag bad" : "tag";
    fill(o.$("diag"), diagnosticsView(all));
  });
  return {
    /** Keeps what the host or a tool reports; the next show lists it. @param {readonly ListedDiagnostic[]} reported */
    report: (reported) => diagnostics.report(reported),
    /** @param {ListedStatus} [shown]  a snapshot's status, in place of reading the run's */
    show(shown) {
      const { halted, page, run } = runDiagnostics(shown ?? o.status());
      diagnostics.replace("tests", testDiagnostics(o.tests()));
      diagnostics.replace("load", o.load() ?? []);
      diagnostics.replace("halted", halted);
      diagnostics.replace("page", page);
      diagnostics.replace("run", run);
      diagnostics.notify();
    },
  };
}
