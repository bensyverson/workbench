// The state of one run and of each kernel call in it: the shared budget, and a call's scope.

import { trapError, DEFAULT_BUDGET } from "../ir/trap.js";
import { LineTable } from "../parse/lexer.js";

/** @import { Kernel, Span, TrapKind } from "../ir/ir.js" */
/** @import { RunEnv, Value } from "./interp.js" */

export const DEFAULT_MAX_STEPS = DEFAULT_BUDGET.steps;
export const DEFAULT_MAX_DEPTH = DEFAULT_BUDGET.depth;
export const DEFAULT_MAX_CELLS = DEFAULT_BUDGET.cells;

/** A block's names. A name is bound by `let` (or a parameter, a loop's counter or item) and found by walking outward. */
export class Scope {
  /** @param {Scope | null} parent */
  constructor(parent) {
    this.parent = parent;
    /** @type {Map<string, Value>} */
    this.vars = new Map();
  }

  /** @param {string} name @param {Value} value */
  declare(name, value) { this.vars.set(name, value); }

  /** @param {string} name @returns {Scope} */
  owner(name) {
    /** @type {Scope | null} */
    let s = this;
    while (s && !s.vars.has(name)) s = s.parent;
    if (!s) throw new Error(`'${name}' is not bound`);
    return s;
  }

  /** @param {string} name */
  get(name) { return this.owner(name).vars.get(name); }

  /** @param {string} name @param {Value} value */
  assign(name, value) { this.owner(name).vars.set(name, value); }
}

/**
 * What every call in one `run` shares.
 * @typedef {object} Machine
 * @property {RunEnv} env
 * @property {number} steps  Loop passes and calls so far.
 * @property {number} cells  List items made so far (an array literal's, a concatenation's, a push's).
 * @property {(kernel: Kernel, args: Value[], depth: number) => Value} call  Runs a kernel; set by `run.js`.
 */

/**
 * One kernel call.
 * @typedef {object} Frame
 * @property {Machine} m
 * @property {Kernel} kernel
 * @property {Scope} scope  The innermost block's.
 * @property {number} depth
 */

/**
 * The line of `offset` in `src`, from 1, by kit/parse's line table (every JavaScript line terminator), as emitted JS
 * and diagnostics count lines.
 * @param {string} src @param {number} offset
 */
export function lineOf(src, offset) {
  return new LineTable(src).at(offset).line;
}

/**
 * The trap that stops the run at `span` in `kernel` (kit/ir's one shape, which emitted JS throws too).
 * @param {TrapKind} kind @param {Span} span @param {Kernel} kernel @param {number} [limit]
 */
export function trap(kind, span, kernel, limit) {
  return trapError(kind, span, kernel.name, lineOf(kernel.src, span[0]), limit);
}

/**
 * Counts one step (a loop pass entered, or a call) against the budget: at `span` of `kernel`.
 * @param {Machine} m
 * @param {Span} span
 * @param {Kernel} kernel
 */
export function step(m, span, kernel) {
  const limit = m.env.maxSteps ?? DEFAULT_MAX_STEPS;
  if (++m.steps > limit) throw trap("steps", span, kernel, limit);
}

/**
 * Counts `n` extra steps (work a comparison of long strings does) against the budget: at `span` of `kernel`.
 * @param {Machine} m
 * @param {number} n
 * @param {Span} span
 * @param {Kernel} kernel
 */
export function chargeSteps(m, n, span, kernel) {
  if (n === 0) return;
  const limit = m.env.maxSteps ?? DEFAULT_MAX_STEPS;
  m.steps += n;
  if (m.steps > limit) throw trap("steps", span, kernel, limit);
}

/**
 * Counts `n` list items made against the cell budget, at `span` of `kernel`.
 * @param {Machine} m @param {number} n @param {Span} span @param {Kernel} kernel
 */
export function cells(m, n, span, kernel) {
  const limit = m.env.maxCells ?? DEFAULT_MAX_CELLS;
  m.cells += n;
  if (m.cells > limit) throw trap("cells", span, kernel, limit);
}

/**
 * Tells the hook about a finished node.
 * @param {Frame} f
 * @param {{ k: string, span: Span }} node
 * @param {boolean} stmt
 * @param {Value} value
 * @param {string} path
 */
export function report(f, node, stmt, value, path) {
  f.m.env.onNode?.({ kind: node.k, stmt, span: node.span, value, path, kernel: f.kernel.name, depth: f.depth });
}
