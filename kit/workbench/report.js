// How the workbench check says a diagnostic: at which call of the workbench (what ctx.error's `at` takes), with the
// sides it is about, and at which line another call is, for a message that cites it.

import { LOCS } from "../define/record.js";

/** @import { Side } from "./types.js" */

/** A call of the workbench: `.part` by the part's name, any other slot's by its place among that slot's calls. @typedef {{ slot: string, name?: string, index?: number }} At */
/** @typedef {{ from?: Side, to?: Side }} Sides */
/**
 * @typedef {object} Report
 * @property {(at: At | undefined, code: string, message: string, tip: string, sides?: Sides) => void} error  `at` undefined: the opening
 * @property {(at: At | undefined, code: string, message: string, tip: string, sides?: Sides) => void} warn
 * @property {(at: At) => number} line  the line of a call
 */

/** @param {object} record  the workbench's, as its check is handed it @param {any} ctx @returns {Report} */
export function reportOf(record, ctx) {
  const slots = /** @type {Record<string, Array<{ loc: { start: { line: number } } }>>} */ (LOCS.get(record)?.slots ?? {});
  const parts = Object.keys(/** @type {any} */ (record).part ?? {});
  const say = (/** @type {"error" | "warn"} */ how) => (/** @type {At | undefined} */ at, /** @type {string} */ code, /** @type {string} */ message, /** @type {string} */ tip, /** @type {Sides} */ sides = {}) => ctx[how](code, message, { ...(at ? { at } : {}), tip, ...sides });
  return {
    error: say("error"),
    warn: say("warn"),
    line: (at) => slots[at.slot]?.[at.index ?? (at.name !== undefined ? parts.indexOf(at.name) : 0)]?.loc.start.line ?? 0,
  };
}

/** @param {string} name @returns {At} */
export const atPart = (name) => ({ slot: "part", name });
/** @param {string} slot @param {number} index @returns {At} */
export const atCall = (slot, index) => ({ slot, index });
