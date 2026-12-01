// The CPU tier's trap: the one Error shape every backend throws when a call runs out of a budget, stores outside a
// list, or hands a boundary a list longer than it holds. kit/interp calls `trapError`; kit/emit/js embeds its source
// (`TRAP_SOURCE`), so the two cannot drift. It must stay self-contained: no imports, no outer names.

/** @import { TrapKind, Span } from "./ir.js" */

/**
 * The budgets' defaults: steps (loop passes and calls), depth (call nesting), cells (list items made). Depth is half
 * the smallest interpreter figure measured: V8 744–752, JavaScriptCore 3584, SpiderMonkey not measured (2026-11-29,
 * `node scripts/cpu-depth/measure.js` and scripts/cpu-depth/page.html; scripts/cpu-depth/README.md).
 */
export const DEFAULT_BUDGET = Object.freeze({ steps: 10_000_000, depth: 372, cells: 10_000_000 });

/**
 * The Error that stops a CPU-tier call, with `trap: { kind, span, kernel, line }`.
 * @param {TrapKind} kind @param {Span} span @param {string} kernel @param {number} line
 * @param {number} [limit]  the budget that ran out, or the boundary's max, for the message
 * @returns {Error}
 */
export function trapError(kind, span, kernel, line, limit) {
  const what = kind === "steps" ? `the step budget (${limit}) ran out`
    : kind === "depth" ? `calls nested past the depth budget (${limit})`
      : kind === "cells" ? `the cell budget (${limit}) ran out`
        : kind === "index" ? "an item store or a fromUtf16Codes range fell outside its list"
          : `a list longer than its boundary's max (${limit}) crossed it`;
  const e = new Error(`${what} in ${kernel} at line ${line}`);
  /** @type {any} */ (e).trap = { kind, span: [span[0], span[1]], kernel, line };
  return e;
}

/** `trapError`'s source, for code that cannot import it (emitted JS). */
export const TRAP_SOURCE = trapError.toString();
