// A pane as a sequence of tokens, from the two sides that must agree: `wb run`'s `print pane=` rows (the headless side) and the
// page's DOM for the same pane (what the probe in probe.js reads). A token is an element (tag and attributes) or a run of text.
// A view of panels prints only its text boxes, one a row, so its tokens are texts; a view of markup (HTML, SVG) prints the
// markup, so its tokens are elements and the texts between them.

/**
 * @typedef {{ kind: "tag", tag: string, attrs: Record<string, string> }} TagToken an element: its lower-case name and attributes
 * @typedef {{ kind: "text", text: string }} TextToken text with its whitespace collapsed (never empty)
 * @typedef {TagToken | TextToken} Token
 */

const ENTITIES = /** @type {Record<string, string>} */ ({ amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: " " });

/** @param {string} s */
function unescape(s) {
  return s.replace(/&(#x[0-9a-f]+|#[0-9]+|[a-z]+);/gi, (all, name) => {
    if (name[0] === "#") return String.fromCodePoint(name[1] === "x" || name[1] === "X" ? parseInt(name.slice(2), 16) : parseInt(name.slice(1), 10));
    return ENTITIES[name.toLowerCase()] ?? all;
  });
}

/** Collapses runs of whitespace to one space and trims. @param {string} s */
export function squash(s) {
  return s.replace(/\s+/g, " ").trim();
}

/** The tag of one `<...>` token (an open, a self-close or a close), as `[name, attrs]`; a close tag has no attributes. */
const TAG = /<(\/?)([a-zA-Z][\w:-]*)((?:\s+[^\s=>/]+(?:="[^"]*")?)*)\s*(\/?)>/y;
const ATTR = /([^\s=>/]+)(?:="([^"]*)")?/g;

/**
 * The tokens of printed markup, in document order; a close tag gives none. Text between tags is one token, squashed.
 * @param {string} markup
 * @returns {Token[]}
 */
export function tokensOfMarkup(markup) {
  /** @type {Token[]} */
  const out = [];
  let i = 0;
  const text = (/** @type {string} */ s) => {
    const t = squash(unescape(s));
    if (t) out.push({ kind: "text", text: t });
  };
  while (i < markup.length) {
    const lt = markup.indexOf("<", i);
    if (lt < 0) return text(markup.slice(i)), out;
    if (lt > i) text(markup.slice(i, lt));
    TAG.lastIndex = lt;
    const m = TAG.exec(markup);
    if (!m) throw new Error(`tokensOfMarkup: no tag at ${JSON.stringify(markup.slice(lt, lt + 60))}`);
    i = lt + m[0].length;
    if (m[1] === "/") continue;
    /** @type {Record<string, string>} */
    const attrs = {};
    for (const a of m[3].matchAll(ATTR)) attrs[a[1]] = unescape(a[2] ?? "");
    out.push({ kind: "tag", tag: m[2].toLowerCase(), attrs });
  }
  return out;
}

/**
 * The tokens of a pane's printed rows: markup when the first row opens a tag, else one text a row (the text boxes of a panel).
 * @param {readonly string[]} rows
 * @returns {{ markup: boolean, tokens: Token[] }}
 */
export function tokensOfRows(rows) {
  const markup = rows.length > 0 && rows[0].trimStart().startsWith("<");
  if (markup) return { markup, tokens: tokensOfMarkup(rows.join("\n")) };
  return { markup, tokens: rows.map(squash).filter((t) => t !== "").map((text) => ({ kind: "text", text })) };
}

/**
 * Whether the page's token stands for the printed one: the same text, or the same element with every printed attribute equal
 * (the page may add its own, as `data-wb-*` marks).
 * @param {Token} want
 * @param {Token} got
 */
export function matches(want, got) {
  if (want.kind === "text") return got.kind === "text" && got.text === want.text;
  return got.kind === "tag" && got.tag === want.tag && Object.entries(want.attrs).every(([k, v]) => got.attrs[k] === v);
}

/**
 * @typedef {{ ok: true } | { ok: false, at: number, want: Token | null, got: Token | null, wantCount: number, gotCount: number }} Comparison
 */

/**
 * The first place the page's tokens differ from the printed ones. A panel prints only its text boxes, so for `textsOnly` the
 * page's elements are dropped and its texts compared one for one. Markup is matched in order, element and text; texts of the
 * page next to each other are one (a browser may split a run of text).
 * @param {readonly Token[]} want
 * @param {readonly Token[]} got
 * @param {{ textsOnly?: boolean }} [how]
 * @returns {Comparison}
 */
export function compare(want, got, { textsOnly = false } = {}) {
  const w = want;
  const g = textsOnly ? got.filter((t) => t.kind === "text") : joinTexts(got);
  const n = Math.max(w.length, g.length);
  for (let at = 0; at < n; at++) {
    if (at >= w.length || at >= g.length || !matches(w[at], g[at])) {
      return { ok: false, at, want: w[at] ?? null, got: g[at] ?? null, wantCount: w.length, gotCount: g.length };
    }
  }
  return { ok: true };
}

/** @param {readonly Token[]} tokens @returns {Token[]} */
function joinTexts(tokens) {
  /** @type {Token[]} */
  const out = [];
  for (const t of tokens) {
    const last = out.at(-1);
    if (t.kind === "text" && last?.kind === "text") out[out.length - 1] = { kind: "text", text: `${last.text} ${t.text}` };
    else out.push(t);
  }
  return out;
}

/** One token as a short line for a failure message. @param {Token | null} t */
export function show(t) {
  if (t === null) return "(nothing)";
  if (t.kind === "text") return JSON.stringify(t.text.length > 160 ? `${t.text.slice(0, 160)}...` : t.text);
  const attrs = Object.entries(t.attrs).map(([k, v]) => ` ${k}="${v.length > 60 ? `${v.slice(0, 60)}...` : v}"`).join("");
  return `<${t.tag}${attrs}>`;
}
