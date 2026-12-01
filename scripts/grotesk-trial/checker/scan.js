// What the checker reads as text: the hand-in's files (network and Node built-ins), REPORT.md's sections, the stem
// width literal a mutation changes, and whether the page offers actions.

import { readdir, readFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/** Every file of the hand-in's code: workbench.js and the `.js` files under each package folder. @param {string} dir @param {string[]} packages */
export async function codeFiles(dir, packages) {
  /** @type {string[]} */
  const found = [join(dir, "workbench.js")];
  /** @param {string} d */
  const walk = async (d) => {
    for (const e of await readdir(d, { withFileTypes: true })) {
      if (e.name.startsWith(".")) continue;
      if (e.isDirectory()) await walk(join(d, e.name));
      else if (e.name.endsWith(".js")) found.push(join(d, e.name));
    }
  };
  for (const p of packages) await walk(join(dir, p));
  return found;
}

const FORBIDDEN = /** @type {Array<[RegExp, string]>} */ ([
  [/\bfetch\s*\(/, "fetch"],
  [/\bXMLHttpRequest\b/, "XMLHttpRequest"],
  [/\bWebSocket\b/, "WebSocket"],
  [/\bsendBeacon\b/, "sendBeacon"],
  [/\bimportScripts\b/, "importScripts"],
  [/\bEventSource\b/, "EventSource"],
  [/\bimport\s*\(/, "a dynamic import"],
  [/\brequire\s*\(/, "require"],
  [/\bfrom\s+["']node:/, "a node: import"],
  [/\bfrom\s+["'](?:fs|path|os|child_process|http|https|net|crypto|zlib|stream|buffer|url|util)["']/, "a Node built-in import"],
  [/\bprocess\.(?:env|argv|cwd|exit|stdout)\b/, "process"],
  [/\bBuffer\b/, "Buffer"],
  [/https?:\/\/(?!www\.w3\.org\/)/, "a URL"],
]);

/**
 * Network and Node built-in use in a file's text, by line, comments skipped.
 * @param {string} text @returns {Array<{ line: number, what: string }>}
 */
export function forbiddenIn(text) {
  const hits = [];
  const lines = text.split("\n");
  for (let i = 0; i < lines.length; i++) {
    // a // comment starts at the line's start or after a space, so the // of a URL in a string stays
    const code = lines[i].replace(/(^|\s)\/\/.*$/, "").replace(/\/\*.*?\*\//g, "");
    const found = FORBIDDEN.filter(([re]) => re.test(code)).map(([, what]) => what);
    if (found.length) hits.push({ line: i + 1, what: found.join(" and ") });
  }
  return hits;
}

/** REPORT.md's sections, in the order rules.md lists them, as a heading's opening words. */
export const REPORT_SECTIONS = Object.freeze(["What I built", "Where the documents misled me", "What I had to guess", "Kit gaps", "Difficulty"]);

/**
 * Which sections REPORT.md lacks, and the bullet lines under its Kit gaps.
 * @param {string} text @returns {{ missing: string[], gaps: string[] }}
 */
export function reportOf(text) {
  const lines = text.split("\n");
  const headings = lines.map((l, i) => ({ i, name: /^#{1,4}\s*(?:\d+[.)]\s*)?(.*?)\s*$/.exec(l)?.[1] ?? null })).filter((h) => h.name !== null);
  const missing = REPORT_SECTIONS.filter((s) => !headings.some((h) => h.name?.toLowerCase().startsWith(s.toLowerCase())));
  const gapAt = headings.findIndex((h) => h.name?.toLowerCase().startsWith("kit gaps"));
  /** @type {string[]} */
  let gaps = [];
  if (gapAt >= 0) {
    const end = headings[gapAt + 1]?.i ?? lines.length;
    gaps = lines.slice(headings[gapAt].i + 1, end).map((l) => l.trim()).filter((l) => /^[-*]\s+\S/.test(l)).map((l) => l.replace(/^[-*]\s+/, ""));
  }
  return { missing, gaps };
}

// A number written after a name that contains "stem" (`stem: 84`, `stemWidth: 84`), or a call's first number (`.stem(84)`).
const STEM_LITERAL = /(\b\w*[sS]tem\w*\s*:\s*|\.\w*[sS]tem\w*\(\s*)(-?\d+(?:\.\d+)?)/g;

/**
 * The text with every stem width literal multiplied by `factor` (rounded to a whole number), and how many there were.
 * @param {string} text @param {number} factor @returns {{ text: string, count: number }}
 */
export function mutateStem(text, factor) {
  let count = 0;
  const out = text.replace(STEM_LITERAL, (_m, head, n) => { count++; return `${head}${Math.round(Number(n) * factor)}`; });
  return { text: out, count };
}

/**
 * The text of a change with every number replaced, so that two texts that differ only in number literals read equal.
 * @param {string} text
 */
export const withoutNumbers = (text) => text.replace(/-?\d+(?:\.\d+)?(?:e[+-]?\d+)?/gi, "#");

/**
 * Whether the page's host calls a declared action: `runAction` named in a source file of kit/page/host or kit/core
 * (tests excluded). The kit gap KG01 is open while it does not.
 * @returns {Promise<boolean>}
 */
export async function pageOffersActions() {
  const kit = fileURLToPath(new URL("../../../kit/", import.meta.url));
  for (const folder of ["page/host", "core"]) {
    const dir = join(kit, folder);
    for (const e of await readdir(dir, { withFileTypes: true })) {
      if (!e.isFile() || !e.name.endsWith(".js")) continue;
      if (/\brunAction\b/.test(await readFile(join(dir, e.name), "utf8"))) return true;
    }
  }
  return false;
}

