// A bundled page with its core damaged on purpose: what a browser does when the page's own wasm is unusable. The page promises its
// error in the page ("The page could not start: ..."), not a blank one (web/boot.js, web/test/boot-gzip-bad.test.mjs for node).

import { gunzipSync, gzipSync } from "node:zlib";

/**
 * How the core is damaged.
 *  - `not-gzip`: the base64 is text that is not a gzip stream (the inflater refuses it in the page's own script).
 *  - `bad-magic`: a gzip stream of a file that is not wasm (the engine refuses it, in the worker).
 *  - `truncated`: a valid gzip stream of the first half of the wasm (the engine refuses it, in the worker).
 * @typedef {"not-gzip" | "bad-magic" | "truncated"} Damage
 */

/** @type {readonly Damage[]} */
export const DAMAGES = ["not-gzip", "bad-magic", "truncated"];

const CORE = /(<script\b[^>]*\bid="wb-wasm"[^>]*>)([^<]*)(<\/script>)/;

/**
 * The page with its core damaged. Throws when the page carries no inlined core.
 * @param {string} html a `wb bundle` page
 * @param {Damage} damage
 * @returns {string}
 */
export function corrupt(html, damage) {
  const m = CORE.exec(html);
  if (!m) throw new Error("corrupt: the page has no <script id=\"wb-wasm\"> to damage");
  const [whole, open, body, close] = m;
  if (!/data-encoding="gzip"/.test(open)) throw new Error("corrupt: the page's core is not gzipped; this test damages a gzipped one");
  const wasm = gunzipSync(Buffer.from(body.trim(), "base64"));
  /** @type {Buffer} */
  let bytes;
  if (damage === "not-gzip") bytes = Buffer.from("this is not gzip data at all, and the page must say so");
  else if (damage === "bad-magic") bytes = gzipSync(Buffer.concat([Buffer.from("notw"), wasm.subarray(4)]));
  else bytes = gzipSync(wasm.subarray(0, wasm.length >> 1));
  return html.replace(whole, () => `${open}${bytes.toString("base64")}${close}`);
}
