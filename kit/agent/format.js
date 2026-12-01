// A value eval code returned or logged, as the text the tool gives back, and that text cut to what a tool result may hold.

/** The most a tool result may take, as the bytes of its JSON string: well under `sample`'s 32 KB, and re-read each round. */
export const MAX_RESULT_BYTES = 16 * 1024;
/** A value whose JSON is longer than this is indented. */
const INLINE_CHARS = 200;

/** @param {string} _key @param {unknown} v */
function replacer(_key, v) {
  if (typeof v === "number") return Number.isFinite(v) ? v : String(v);
  if (typeof v === "bigint") return String(v);
  if (typeof v === "function") return "[a function]";
  if (v instanceof Promise) return "[a Promise: await it]";
  if (v instanceof Map) return [...v];
  if (v instanceof Set || (ArrayBuffer.isView(v) && !(v instanceof DataView))) return Array.from(/** @type {Iterable<unknown>} */ (v));
  return v;
}

/** A string as it is; anything else as JSON, with what JSON cannot hold named. @param {unknown} v @returns {string} */
export function printed(v) {
  if (typeof v === "string") return v;
  try {
    const inline = JSON.stringify(v, replacer);
    if (inline === undefined) return String(v);
    return inline.length <= INLINE_CHARS ? inline : JSON.stringify(v, replacer, 1);
  } catch (e) {
    return e instanceof TypeError && /circular|cyclic/i.test(e.message) ? "[a value that holds itself cannot be printed]" : `[a value that cannot be printed: ${e instanceof Error ? e.message : e}]`;
  }
}

/** @param {string} text */
const bytes = (text) => new TextEncoder().encode(JSON.stringify(text)).length;

/** The text, or its start and how to get less, within MAX_RESULT_BYTES. @param {string} text */
export function cut(text) {
  if (bytes(text) <= MAX_RESULT_BYTES) return text;
  const note = (/** @type {number} */ n) => `\n... cut: ${n} of ${text.length} characters. Return less: pick fields, slice the array or the string, or search it.`;
  /** @param {number} n  a start that does not end between a surrogate pair's halves */
  const start = (n) => text.slice(0, /[\uD800-\uDBFF]/.test(text[n - 1] ?? "") ? n - 1 : n);
  let low = 0;
  let high = Math.min(text.length, MAX_RESULT_BYTES);
  while (low < high) {
    const mid = Math.ceil((low + high) / 2);
    if (bytes(start(mid) + note(mid)) <= MAX_RESULT_BYTES) low = mid;
    else high = mid - 1;
  }
  const kept = start(low);
  return kept + note(kept.length);
}
