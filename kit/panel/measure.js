// Text width and line breaks with no browser. One monospace size: 11 px, 15 px lines. Advances are 0.62 em for
// Latin, Greek, Cyrillic and common punctuation, 1 em for wide and unknown characters, 1.37 em for emoji
// (project/2026-11-30-preview-spike-findings.md), so a measured face is never wider than the solver says.

export const SIZE = 11;
export const LINE = 15;
const NARROW = 0.62;
const UNKNOWN = 1;
const EMOJI = 1.37;

/** The ranges the nominal advance stands for: Latin, Greek, Cyrillic and punctuation. */
const COVERED = [[0x20, 0x7e], [0xa0, 0x24f], [0x370, 0x3ff], [0x400, 0x52f], [0x1e00, 0x1eff], [0x2010, 0x205e], [0x20a0, 0x20c0]];
/** East Asian Wide and Fullwidth blocks, coarsely. */
const WIDE = [[0x1100, 0x115f], [0x2e80, 0x303e], [0x3041, 0x33ff], [0x3400, 0x4dbf], [0x4e00, 0x9fff], [0xa000, 0xa4cf], [0xac00, 0xd7a3], [0xf900, 0xfaff], [0xfe30, 0xfe4f], [0xff00, 0xff60], [0xffe0, 0xffe6], [0x20000, 0x3fffd]];
/** Scripts the solver cannot place: right to left, or shaped. */
const UNSUPPORTED = /[\p{Script=Hebrew}\p{Script=Arabic}\p{Script=Devanagari}\p{Script=Bengali}\p{Script=Gurmukhi}\p{Script=Gujarati}\p{Script=Tamil}\p{Script=Telugu}\p{Script=Kannada}\p{Script=Malayalam}\p{Script=Thai}]/u;

const segmenter = new Intl.Segmenter("en", { granularity: "grapheme" });
/** @param {string} text @returns {string[]} */
export const graphemes = (text) => Array.from(segmenter.segment(text), (s) => s.segment);

const within = (/** @type {number[][]} */ ranges, /** @type {number} */ cp) => ranges.some(([lo, hi]) => cp >= lo && cp <= hi);

/** What one grapheme is, by its first code point. @param {string} g @returns {"emoji" | "wide" | "zero" | "narrow"} */
export function classOf(g) {
  if (/\p{Emoji_Presentation}/u.test(g) || g.includes("️")) return "emoji";
  if (within(WIDE, /** @type {number} */ (g.codePointAt(0)))) return "wide";
  if (/^[\p{Mn}\p{Me}\p{Cf}]+$/u.test(g)) return "zero";
  return "narrow";
}

/** One grapheme's advance in em, and whether it is a guess. @param {string} g */
function advance(g) {
  const kind = classOf(g);
  if (kind === "zero") return { em: 0, guessed: false };
  if (kind === "emoji") return { em: EMOJI, guessed: true };
  // A grapheme of several code points counts its base.
  const base = /** @type {number} */ (g.normalize("NFD").codePointAt(0));
  if (kind === "narrow" && within(COVERED, base)) return { em: NARROW, guessed: false };
  return { em: UNKNOWN, guessed: true };
}

/** The width in px, not rounded. @param {string} text */
export function exactWidth(text) {
  // Most strings need no segmenting, which is most of a solve's time.
  if (/^[ -~]*$/.test(text)) return text.length * NARROW * SIZE;
  let em = 0;
  for (const g of graphemes(text)) em += advance(g).em;
  return em * SIZE;
}

/** The width in whole px, rounded up. @param {string} text */
export const textWidth = (text) => Math.max(0, Math.ceil(exactWidth(text) - 1e-6));

/** The characters of `text` whose width is a guess, or that are not supported, each once. @param {string} text */
export const unmeasured = (text) => [...new Set(graphemes(text).filter((g) => UNSUPPORTED.test(g) || advance(g).guessed))];

const fits = (/** @type {string} */ text, /** @type {number} */ room) => exactWidth(text) <= room + 1e-6;

/**
 * Greedy wrap: break after a space, after a hyphen that follows a letter or digit, and before or after a wide
 * character; a token wider than the box breaks anywhere.
 * @param {string} text
 * @param {number} room  px
 * @returns {string[]}
 */
export function wrap(text, room) {
  /** @type {string[]} */
  const tokens = [];
  let token = "";
  for (const g of graphemes(text)) {
    if (classOf(g) === "wide") { if (token) tokens.push(token); tokens.push(g); token = ""; continue; }
    token += g;
    if (g === " " || (g === "-" && /[\p{L}\p{N}]-$/u.test(token))) { tokens.push(token); token = ""; }
  }
  if (token) tokens.push(token);
  /** @type {string[]} */
  const lines = [];
  let line = "";
  for (const t of tokens) {
    if (fits((line + t).trimEnd(), room)) { line += t; continue; }
    if (line) { lines.push(line.trimEnd()); line = ""; }
    if (fits(t.trimEnd(), room)) { line = t; continue; }
    for (const g of graphemes(t)) {
      if (line && !fits((line + g).trimEnd(), room)) { lines.push(line.trimEnd()); line = ""; }
      line += g;
    }
  }
  if (line) lines.push(line.trimEnd());
  return lines;
}

/**
 * The text a single line shows: whole, or cut with an ellipsis.
 * @param {string} text
 * @param {number} room  px
 */
export function truncate(text, room) {
  if (fits(text, room)) return { text, clipped: false };
  const ellipsis = exactWidth("…");
  let out = "";
  for (const g of graphemes(text)) {
    if (exactWidth(out + g) + ellipsis > room + 1e-6) break;
    out += g;
  }
  return { text: `${out}…`, clipped: true };
}
