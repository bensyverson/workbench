// The CPU tier's text operations (the `text` need; project/2026-12-01-strings-design-draft.md, section 3.1): a string's
// UTF-16 code units as numbers, and the string of a range of such numbers. kit/interp calls these; kit/emit/js embeds
// their source (`TEXT_SOURCE`), so the two cannot drift. Each must stay self-contained: no imports, no outer names.

/**
 * The UTF-16 code units of `s`, in order (a character above U+FFFF is two).
 * @param {string} s
 * @returns {number[]}
 */
export function codeUnits(s) {
  const out = new Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}

/**
 * Whether `xs[a..b)` is a range of the list: whole numbers with `0 <= a <= b <= length`. `b` is the length when it is
 * undefined (an omitted end).
 * @param {number[]} xs @param {number} a @param {number | undefined} b
 * @returns {boolean}
 */
export function rangeFits(xs, a, b) {
  const end = b === undefined ? xs.length : b;
  return Number.isInteger(a) && Number.isInteger(end) && a >= 0 && a <= end && end <= xs.length;
}

/**
 * The string of `xs[a..b)`, each item taken as `String.fromCharCode` takes it (to an unsigned 16-bit integer). Built in
 * chunks, since an engine passes only so many arguments to one call. The range must fit (`rangeFits`).
 * @param {number[]} xs @param {number} a @param {number | undefined} b
 * @returns {string}
 */
export function unitsToString(xs, a, b) {
  const end = b === undefined ? xs.length : b;
  let out = "";
  for (let i = a; i < end; i += 4096) out += String.fromCharCode.apply(null, xs.slice(i, Math.min(i + 4096, end)));
  return out;
}

/**
 * The steps a comparison of two strings costs beyond its own: one per 256 units of the shorter, rounded down,
 * since the comparison reads up to that many and the step budget does not otherwise see the work (probe 4 of the strings
 * draft: 35 us per compare of two equal 1 MB strings, so 10^7 such compares would run for minutes). Under 256 units
 * it is free. An enum or a literal operand is O(1) and is never charged, nor is a null (or missing) optional one.
 * @param {string | null | undefined} a @param {string | null | undefined} b
 * @returns {number}
 */
export function compareCharge(a, b) {
  return typeof a === "string" && typeof b === "string" ? Math.floor(Math.min(a.length, b.length) / 256) : 0;
}

/** The text functions' source, for code that cannot import them (emitted JS). */
export const TEXT_SOURCE = [codeUnits, rangeFits, unitsToString].map((f) => f.toString()).join("\n");

/** `compareCharge`'s source: every CPU-tier Kernel can compare strings, text need or not. */
export const COMPARE_CHARGE_SOURCE = compareCharge.toString();

/** Whether a type is `str` or an optional `str`: the operands a comparison charge covers. @param {import("./ir.js").Type} t */
export const isStrOperand = (t) => t === "str" || (typeof t === "object" && "opt" in t && t.opt === "str");

/** The operators that compare two strings by reading them (an operand pair that is each `str` or `opt str`). */
export const COMPARE_OPS = new Set(["eq", "ne", "lt", "le", "gt", "ge"]);
