// The CPU tier's budgets in emitted JS (project/2026-11-27-cpu-tier-draft.md, section 5): a prelude that counts steps
// (a call entered, a loop pass), call depth and cells (list items made) exactly as kit/interp does, and throws kit/ir's
// one trap shape. Only a Kernel lowered under the CPU tier (`tier: "cpu"`) uses it.
//
// The counters live on one object per realm, under a registered symbol, because a program's Kernels are
// instantiated apart (each with its own prelude) yet one entry call runs through several of them. An entry call is a
// call made at depth 0, and it starts the step and cell counts afresh. JavaScript runs one call at a time per realm,
// so the counters are never shared by two calls.

import { TRAP_SOURCE, DEFAULT_BUDGET } from "../../ir/trap.js";

/** The registered symbol's key. */
const KEY = "workbench.kit.cpuBudget";

/**
 * @typedef {object} BudgetState
 * @property {number} s  steps so far in this entry call
 * @property {number} c  cells so far
 * @property {number} d  calls active
 * @property {{ steps: number, depth: number, cells: number }} limits
 */

/** The realm's counters, made on first use. @returns {BudgetState} */
function state() {
  const g = /** @type {Record<symbol, BudgetState>} */ (/** @type {unknown} */ (globalThis));
  const k = Symbol.for(KEY);
  return (g[k] ??= { s: 0, c: 0, d: 0, limits: { ...DEFAULT_BUDGET } });
}

/**
 * Runs `fn` with lower budgets (a test's, a host's), restoring them after. A budget is never raised above its
 * default: a larger figure is the default.
 * @template R
 * @param {{ steps?: number, depth?: number, cells?: number }} limits @param {() => R} fn
 * @returns {R}
 */
export function withBudget(limits, fn) {
  const st = state();
  const saved = st.limits;
  st.limits = {
    steps: Math.min(limits.steps ?? DEFAULT_BUDGET.steps, DEFAULT_BUDGET.steps),
    depth: Math.min(limits.depth ?? DEFAULT_BUDGET.depth, DEFAULT_BUDGET.depth),
    cells: Math.min(limits.cells ?? DEFAULT_BUDGET.cells, DEFAULT_BUDGET.cells),
  };
  try { return fn(); } finally { st.limits = saved; }
}

/** The steps and cells the last entry call counted (so far, while one runs). */
export function usage() {
  const st = state();
  return { steps: st.s, cells: st.c };
}

/** The prelude every CPU-tier Kernel's emitted source needs: the counters and the trap. */
export const BUDGET_PRELUDE = `const $B = (globalThis[Symbol.for(${JSON.stringify(KEY)})] ??= { s: 0, c: 0, d: 0, limits: ${JSON.stringify(DEFAULT_BUDGET)} });
const $trapError = ${TRAP_SOURCE};
function $enter(k, s, e, line) {
  if ($B.d === 0) { $B.s = 0; $B.c = 0; }
  if ($B.d > $B.limits.depth) throw $trapError("depth", [s, e], k, line, $B.limits.depth);
  if (++$B.s > $B.limits.steps) throw $trapError("steps", [s, e], k, line, $B.limits.steps);
  $B.d++;
}
function $step(k, s, e, line) { if (++$B.s > $B.limits.steps) throw $trapError("steps", [s, e], k, line, $B.limits.steps); }
function $cells(n, k, s, e, line) { $B.c += n; if ($B.c > $B.limits.cells) throw $trapError("cells", [s, e], k, line, $B.limits.cells); }
function $arr(xs, k, s, e, line) { $cells(xs.length, k, s, e, line); return xs; }
function $push(xs, v, k, s, e, line) { $cells(1, k, s, e, line); xs.push(v); }
function $setItem(xs, i, v, k, s, e, line) { if (!(Number.isInteger(i) && i >= 0 && i < xs.length)) throw $trapError("index", [s, e], k, line); xs[i] = v; }
function $cap(xs, max, k, s, e, line) { if (xs.length > max) throw $trapError("capacity", [s, e], k, line, max); return xs; }`;
