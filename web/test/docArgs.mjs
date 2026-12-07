// The arguments of the core's `loadTexts` call for one document, as the page opens every file (the core has no other
// way to open one). `call("loadTexts", ...docArgs(name, text, t))`; a host call that takes its arguments as a list
// takes `docArgs(name, text, t)` as the list.
import { encodeOpen } from "../abi.js";

/**
 * @param {string} name
 * @param {string} text
 * @param {number} t
 * @returns {[Uint8Array, number]}
 */
export function docArgs(name, text, t) {
  return [encodeOpen({ program: { name, text } }), t];
}
