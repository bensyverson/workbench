// A line-level scan of a leg's JavaScript for what a workbench file must not do: reach the network, or use a Node
// built-in. The kit refuses most imports by itself (K007); this names the intent, and catches what an import does not
// (`fetch`, a URL in a string). It reads text, so a determined author can hide a call; it is a tripwire, not a sandbox.

/** The rules: a code word, the pattern, and what it finds. */
/** @type {Array<[string, RegExp, string]>} */
const RULES = [
  ["network", /\bfetch\s*\(/, "a call to fetch"],
  ["network", /\bXMLHttpRequest\b/, "XMLHttpRequest"],
  ["network", /\bWebSocket\b/, "WebSocket"],
  ["network", /\bEventSource\b/, "EventSource"],
  ["network", /\bsendBeacon\b/, "sendBeacon"],
  ["network", /\bimport\s*\(/, "a dynamic import"],
  ["network", /https?:\/\/(?!www\.w3\.org\/)/, "a URL"],
  ["node", /["'`]node:/, "a node: specifier"],
  ["node", /\brequire\s*\(/, "require"],
  ["node", /\bprocess\s*\./, "process"],
  ["node", /\bfrom\s+["'](?:fs|path|os|http|https|net|url|crypto|zlib|child_process|worker_threads|buffer|stream|util)["']/, "a Node built-in import"],
];

/**
 * The text with its comments blanked, so a patent's URL in a comment is not a network call. A `//` after a colon is a
 * URL's, not a comment's.
 * @param {string} text
 */
export function withoutComments(text) {
  return text.replace(/\/\*[\s\S]*?\*\//g, (m) => m.replace(/[^\n]/g, " ")).replace(/(^|[^:])\/\/[^\n]*/g, (_, lead) => lead);
}

/**
 * @typedef {{ file: string, line: number, kind: "network" | "node", what: string }} Use
 */

/**
 * Each use in a set of files.
 * @param {Record<string, string>} texts  JavaScript files by path
 * @returns {Use[]}
 */
export function forbiddenUses(texts) {
  /** @type {Use[]} */
  const found = [];
  for (const [file, text] of Object.entries(texts)) {
    withoutComments(text).split("\n").forEach((line, i) => {
      for (const [kind, pattern, what] of RULES) if (pattern.test(line)) found.push({ file, line: i + 1, kind: /** @type {"network" | "node"} */ (kind), what });
    });
  }
  return found;
}
