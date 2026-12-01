// The CPU tier's budgets in emitted JS (project/2026-11-27-cpu-tier-draft.md, section 5): a prelude that counts steps
// (a call entered, a loop pass), call depth and cells (list items made) exactly as kit/interp does, and throws kit/ir's
// one trap shape. Only a Kernel lowered under the CPU tier (`tier: "cpu"`) uses it.
//
// The counters live on one object per realm, under a registered symbol, because a program's Kernels are
// instantiated apart (each with its own prelude) yet one entry call runs through several of them. An entry call is a
// call made at depth 0, and it starts the step and cell counts afresh. JavaScript runs one call at a time per realm,
// so the counters are never shared by two calls.

import { TRAP_SOURCE, DEFAULT_BUDGET } from "../../ir/trap.js";
import { TEXT_SOURCE, COMPARE_CHARGE_SOURCE } from "../../ir/text.js";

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

/**
 * What a Kernel that reads text adds to the budget prelude (the `text` need): kit/ir's own text functions, in a scope of
 * their own so no Kernel name can shadow them, and the two operators with the interpreter's order of checks (the range,
 * then the cells, then the work).
 */
export const TEXT_PRELUDE = `const $text = (() => {
${TEXT_SOURCE}
return { codeUnits, rangeFits, unitsToString };
})();
function $codes(s, k, sp, e, line) { $cells(s.length, k, sp, e, line); return $text.codeUnits(s); }
function $fromCodes(xs, a, b, k, sp, e, line) {
  if (!$text.rangeFits(xs, a, b)) throw $trapError("index", [sp, e], k, line);
  $cells((b === undefined ? xs.length : b) - a, k, sp, e, line);
  return $text.unitsToString(xs, a, b);
}`;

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
function $cap(xs, max, k, s, e, line) { if (xs.length > max) throw $trapError("capacity", [s, e], k, line, max); return xs; }
const $compareCharge = ${COMPARE_CHARGE_SOURCE};
function $cmp(a, b, o, k, s, e, line) {
  const n = $compareCharge(a, b);
  if (n > 0) { $B.s += n; if ($B.s > $B.limits.steps) throw $trapError("steps", [s, e], k, line, $B.limits.steps); }
  switch (o) { case 0: return a === b; case 1: return a !== b; case 2: return a < b; case 3: return a <= b; case 4: return a > b; default: return a >= b; }
}`;

/** The operator codes `$cmp` takes, by IR operator. */
export const CMP_CODES = /** @type {Record<string, number>} */ ({ eq: 0, ne: 1, lt: 2, le: 3, gt: 4, ge: 5 });
