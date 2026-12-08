// Reads a workbench folder's sources for the names a book's links may use: the draft's approximation of a
// resolver (regexes over the text, not a parse), so what it cannot see is listed in the README.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, basename } from "node:path";

/**
 * @typedef {{ lo?: number, hi?: number }} ParamRange
 * @typedef {{
 *   root: string, entries: string[], files: Set<string>, pubLets: Set<string>, lets: Set<string>,
 *   params: Map<string, ParamRange>, controls: Map<string, string>, actions: Set<string>, views: Set<string>,
 *   examples: Set<string>, hasClock: boolean,
 * }} Workbench
 */

/** Folders that are not the workbench: the leg's docs tree, its tools and its book. */
const SKIP = new Set(["wb", "bin", "book", "node_modules", ".claude", ".git"]);

/** @param {string} dir @param {string} root @param {string[]} out */
function walk(dir, root, out) {
  for (const name of readdirSync(dir).sort()) {
    if (SKIP.has(name) || name.startsWith(".")) continue;
    const p = join(dir, name);
    if (statSync(p).isDirectory()) walk(p, root, out);
    else out.push(relative(root, p));
  }
}

/** The text of the braces opened at `open` (an index of `{`), skipping strings and `//` comments.
 * @param {string} text @param {number} open */
export function blockText(text, open) {
  let depth = 0;
  for (let i = open; i < text.length; i++) {
    const c = text[i];
    if (c === '"') {
      for (i++; i < text.length && text[i] !== '"' && text[i] !== "\n"; i++) if (text[i] === "\\") i++;
    } else if (c === "/" && text[i + 1] === "/") {
      while (i < text.length && text[i] !== "\n") i++;
    } else if (c === "{") depth++;
    else if (c === "}" && --depth === 0) return text.slice(open + 1, i);
  }
  return text.slice(open + 1);
}

/** The bodies of every `ui` block in a text.
 * @param {string} text */
export function uiBlocks(text) {
  const out = [];
  const head = /^[ \t]*(?:pub[ \t]+)?ui[ \t]+\w+[^{\n]*\{/gm;
  for (let m = head.exec(text); m; m = head.exec(text)) out.push(blockText(text, m.index + m[0].length - 1));
  return out;
}

/** @param {string} text @param {number} open the index of `(`: the text inside the balanced parens */
function parenText(text, open) {
  let depth = 0;
  for (let i = open; i < text.length; i++) {
    if (text[i] === "(") depth++;
    else if (text[i] === ")" && --depth === 0) return text.slice(open + 1, i);
  }
  return text.slice(open + 1);
}

/** @param {string} s */
const num = (s) => Number(s.replace(/_/g, ""));

/**
 * @param {string} root the workbench folder: its entry `.bench` files sit directly in it, packages below
 * @returns {Workbench}
 */
export function scanWorkbench(root) {
  /** @type {string[]} */
  const paths = [];
  walk(root, root, paths);
  const entries = paths.filter((p) => p.endsWith(".bench") && !p.includes("/"));
  /** @type {Workbench} */
  const wb = {
    root, entries, files: new Set(paths), pubLets: new Set(), lets: new Set(), params: new Map(),
    controls: new Map(), actions: new Set(), views: new Set(), examples: new Set(), hasClock: true,
  };
  for (const rel of entries) {
    const text = readFileSync(join(root, rel), "utf8");
    for (const m of text.matchAll(/^(pub[ \t]+)?let[ \t]+(\w+)/gm)) {
      wb.lets.add(m[2]);
      if (m[1]) wb.pubLets.add(m[2]);
    }
    for (const m of text.matchAll(/^(?:pub[ \t]+)?let[ \t]+(\w+)[^=\n]*=[ \t]*param\(/gm)) {
      const call = parenText(text, m.index + m[0].length - 1);
      const r = /\bin:\s*(-?[\d._]+(?:e[-+]?\d+)?)\s*\.\.\.\s*(-?[\d._]+(?:e[-+]?\d+)?)/.exec(call);
      wb.params.set(m[1], r ? { lo: num(r[1]), hi: num(r[2]) } : {});
    }
    if (/\.clock\(\s*\.none\s*\)/.test(text)) wb.hasClock = false;
  }
  for (const rel of paths) {
    const text = rel.endsWith(".bench") ? readFileSync(join(root, rel), "utf8") : "";
    for (const body of uiBlocks(text)) {
      for (const m of body.matchAll(/^[ \t]*control[ \t]+(\w+)[ \t]*=[ \t]*\.(\w+)/gm)) wb.controls.set(m[1], m[2]);
      for (const m of body.matchAll(/^[ \t]*action[ \t]+(\w+)/gm)) wb.actions.add(m[1]);
      for (const m of body.matchAll(/^[ \t]*fn[ \t]+(\w+)[ \t]*\([ \t]*st\b/gm)) wb.views.add(m[1]);
    }
    if (basename(rel) === "wb-package.json") {
      try {
        const manifest = JSON.parse(readFileSync(join(root, rel), "utf8"));
        for (const e of Array.isArray(manifest.examples) ? manifest.examples : []) wb.examples.add(basename(String(e), ".bench"));
      } catch {
        /* a broken manifest names no examples */
      }
    }
  }
  return wb;
}
