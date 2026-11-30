// What a host reads of a built workbench, and the one-part workbench of a package's example.

import { GRAMMARS } from "../define/sites.js";
import { keptBeside, holdAs } from "../define/held.js";
import { markAlone, unsafeName, safeName } from "./alone.js";
import { programOf } from "../define/grammar.js";
import { registeredFor } from "../define/registry.js";
import { workbench } from "./grammar.js";
import { page } from "./page.js";

/** @import { Composed } from "./types.js" */

/**
 * Whether a built record is a workbench's: its Program is of the kit's workbench Grammar, by identity. The Dialect
 * alone would not do, since a builder gives its Dialect away and anyone may write another Grammar over it.
 * @param {unknown} record  what `run` or `.build()` gave
 */
export const isWorkbench = (record) => record !== null && typeof record === "object" && GRAMMARS.get(record)?.lower === workbench.lower;

/**
 * The composed record, which kit/run runs, and the plan, each wire's conversions as text: what the workbench's check
 * worked out, kept beside the record built.
 * @param {object} record  a built workbench's @returns {{ composed: Composed, plan: string[] }}
 */
export function composedOf(record) {
  if (!isWorkbench(record)) throw new TypeError("composedOf(record): the record is what `run` or `.build()` gave for a workbench(…) Program (isWorkbench says)");
  return /** @type {{ composed: Composed, plan: string[] }} */ (keptBeside(record));
}

/**
 * The names of the Programs a Program holds, and of those they hold. @param {any} program
 * @param {Set<string>} [into] @returns {Set<string>}
 */
function heldNames(program, into = new Set()) {
  for (const [n, h] of program.held) if (!into.has(n)) heldNames(h.program, into.add(n));
  return into;
}

/**
 * A package's example alone, as a workbench: one part, shown, with each Control of its package's UI that plays an
 * Event input wired from the page to that input. Its diagnostics are placed at the example's opening, since it has no
 * line for the calls made here. The check takes it as an example run alone: a required value input with no wire is a
 * warning, and reads its seam type's zero (S113). A Program whose name no part may have is held under a safe one
 * (alone.js's safeName), which the part's `program` says in the composed record.
 * @param {unknown} chain  the example's builder chain
 * @param {{ name?: string, wirePage?: boolean }} [options]  `name`: the workbench's, by default the example's Dialect's;
 *   `wirePage: false` wires no Control, as a test's run needs (its records go in as inputs)
 * @returns {any}  the workbench's builder chain
 */
export function presetOf(chain, { name, wirePage = true } = {}) {
  const part = programOf(chain);
  if (!part) throw new TypeError("presetOf(chain): chain is a Program's builder chain, what an example's function returns");
  const own = part.heldName();
  const renamed = unsafeName(own) === null ? null : { part: safeName(own, heldNames(part)), program: own };
  if (renamed) holdAs(part, renamed.part);
  const ui = wirePage ? registeredFor(part.g.lower).ui : null;
  const controls = Object.entries(/** @type {Record<string, any>} */ (ui?.controls ?? {})).filter(([, c]) => !c.local).map(([n]) => n);
  let wb = /** @type {any} */ (workbench)(name ?? part.g.dialect.name);
  markAlone(/** @type {object} */ (programOf(wb)), { renamed });
  wb = wb.part(chain);
  for (const control of controls) wb = wb.wire(page.out[control], /** @type {any} */ (chain).in[control]);
  wb = wb.show(chain);
  // the calls are made here, not in the example: what the check places at one is placed at the example's opening
  const root = /** @type {any} */ (programOf(wb)).root, opening = /** @type {any} */ (part.root);
  for (const call of [root, ...root.calls]) Object.assign(call, { file: opening.file, loc: opening.loc });
  return wb;
}
