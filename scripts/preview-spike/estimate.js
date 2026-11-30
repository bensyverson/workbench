// Text width and line breaks with no browser: what kit/ code could do. No imports, no Node built-ins.
// Spike code.

const graphemes = new Intl.Segmenter("en", { granularity: "grapheme" });

/** East Asian Wide and Fullwidth blocks, coarsely (Unicode EastAsianWidth.txt has the exact ranges). */
const WIDE = [[0x1100, 0x115f], [0x2e80, 0x303e], [0x3041, 0x33ff], [0x3400, 0x4dbf], [0x4e00, 0x9fff], [0xa000, 0xa4cf], [0xac00, 0xd7a3], [0xf900, 0xfaff], [0xfe30, 0xfe4f], [0xff00, 0xff60], [0xffe0, 0xffe6], [0x20000, 0x3fffd]];

/**
 * What one grapheme is, by its first code point.
 * @param {string} g
 * @returns {"emoji" | "wide" | "zero" | "narrow"}
 */
export function classOf(g) {
  const cp = /** @type {number} */ (g.codePointAt(0));
  if (/\p{Emoji_Presentation}/u.test(g) || g.includes("\uFE0F")) return "emoji";
  if (WIDE.some(([lo, hi]) => cp >= lo && cp <= hi)) return "wide";
  if (/^[\p{Mn}\p{Me}\p{Cf}]+$/u.test(g)) return "zero";
  return "narrow";
}

/** @param {string} text */
export const split = (text) => Array.from(graphemes.segment(text), (s) => s.segment);

/**
 * Advances in em: `table` by single code point, `narrow` for a narrow grapheme the table lacks.
 * @typedef {{ table: Record<string, number>, narrow: number, wide: number, emoji: number }} Metrics
 */

/**
 * One grapheme's advance in em, and whether it was guessed. A grapheme of several code points counts its base.
 * @param {string} g
 * @param {Metrics} m
 * @returns {{ em: number, guessed: boolean }}
 */
export function advance(g, m) {
  const whole = m.table[g];
  if (whole !== undefined) return { em: whole, guessed: false };
  const kind = classOf(g);
  if (kind === "zero") return { em: 0, guessed: false };
  if (kind !== "narrow") return { em: m[kind], guessed: true };
  const base = m.table[String.fromCodePoint(/** @type {number} */ (g.normalize("NFD").codePointAt(0)))];
  return base === undefined ? { em: m.narrow, guessed: true } : { em: base, guessed: false };
}

/**
 * @param {string} text
 * @param {Metrics} m
 * @param {number} size  px
 */
export function width(text, m, size) {
  let em = 0;
  for (const g of split(text)) em += advance(g, m).em;
  return em * size;
}

/**
 * Greedy wrap: break after a space, after a hyphen that follows a letter or digit, and before or after a wide
 * character; a token wider than the box breaks anywhere (CSS `overflow-wrap: anywhere`).
 * @param {string} text
 * @param {Metrics} m
 * @param {number} size
 * @param {number} box  px
 * @returns {string[]}
 */
export function wrap(text, m, size, box) {
  /** @type {string[]} */
  const tokens = [];
  let token = "";
  for (const g of split(text)) {
    if (classOf(g) === "wide") { if (token) tokens.push(token); tokens.push(g); token = ""; continue; }
    token += g;
    if (g === " " || (g === "-" && /[\p{L}\p{N}]-$/u.test(token))) { tokens.push(token); token = ""; }
  }
  if (token) tokens.push(token);
  /** @type {string[]} */
  const lines = [];
  let line = "";
  const fits = (/** @type {string} */ s) => width(s.trimEnd(), m, size) <= box + 1e-6;
  for (const t of tokens) {
    if (fits(line + t)) { line += t; continue; }
    if (line) { lines.push(line); line = ""; }
    if (fits(t)) { line = t; continue; }
    for (const g of split(t)) {
      if (line && !fits(line + g)) { lines.push(line); line = ""; }
      line += g;
    }
  }
  if (line) lines.push(line);
  return lines;
}

/**
 * The text a single-line box shows: whole, or cut with an ellipsis.
 * @param {string} text
 * @param {Metrics} m
 * @param {number} size
 * @param {number} box
 */
export function truncate(text, m, size, box) {
  if (width(text, m, size) <= box + 1e-6) return { text, clipped: false };
  const ellipsis = width("…", m, size);
  let out = "";
  for (const g of split(text)) {
    if (width(out + g, m, size) + ellipsis > box) break;
    out += g;
  }
  return { text: `${out}…`, clipped: true };
}
