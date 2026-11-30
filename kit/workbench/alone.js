// An example run alone (composed.js's presetOf): the fact the check reads of the workbench presetOf made, and the name
// its one part goes by when the Program's own is none a part may have. A workbench file is never marked.

import { GENERATED_VIEWS } from "../define/ui/layout.js";
import { PAGE } from "./page.js";

/** `renamed`: the part's name and its Program's own, where they differ. @typedef {{ renamed: { part: string, program: string } | null }} Alone */

/** @type {WeakMap<object, Alone>}  by the workbench's Program */
const ALONE = new WeakMap();

/** @param {object} program  the workbench's @param {Alone} alone */
export const markAlone = (program, alone) => { ALONE.set(program, alone); };

/** @param {object} program  the workbench's @returns {Alone | undefined} */
export const aloneOf = (program) => ALONE.get(program);

const IDENT = /^[A-Za-z_$][\w$]*$/;

/**
 * Why no part may be named `name`, or null.
 * @param {string} name
 */
export function unsafeName(name) {
  if (name === PAGE) return `'${PAGE}' is the built-in page's name`;
  if (GENERATED_VIEWS.includes(name)) return `'${name}' is a generated view's name in the page tree`;
  return IDENT.test(name) ? null : "a part's name is an identifier (letters, digits, _ and $, not starting with a digit)";
}

/**
 * A name a part may have, made of one that it may not: its other characters become `_`, and what is still reserved or
 * taken gets `_part`.
 * @param {string} name @param {Set<string>} taken  names no part may be given: the Programs the example holds
 */
export function safeName(name, taken) {
  let safe = name.replace(/[^A-Za-z0-9_$]/g, "_");
  if (!IDENT.test(safe)) safe = `_${safe}`;
  while (unsafeName(safe) !== null || taken.has(safe)) safe = `${safe}_part`;
  return safe;
}
