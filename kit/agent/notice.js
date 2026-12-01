// What of the listed diagnostics reports what the page did, not something wrong, marked as such for the agent.

/** @import { ListedDiagnostic } from "../core/types.js" */
/** @typedef {ListedDiagnostic & { notice?: true }} Marked */

const MARK = "notice, not a fault: ";

/**
 * Core lists a new run it started for an edited text as a `LOAD` warning under `editor`, and nothing else is listed
 * so: a refused write there is an error or H011. No code of its own tells it apart.
 * @param {ListedDiagnostic} d
 */
const isNotice = (d) => d.source === "editor" && d.code === "LOAD" && d.severity === "warning";

/**
 * The diagnostics, each notice carrying `notice: true` and saying so in its `text`. The rest are as they are.
 * @param {readonly ListedDiagnostic[]} diagnostics @returns {Marked[]}
 */
export const marked = (diagnostics) => diagnostics.map((d) => (isNotice(d) ? { ...d, notice: /** @type {const} */ (true), text: MARK + d.text } : { ...d }));
