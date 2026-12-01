// The static checks on a leg's JavaScript: the environment (no network, no Node built-in) and rule R1 (no text is read
// in trusted JavaScript). Both read the file's text with comments and string literals blanked, so a word in a comment
// or a message is no violation. The kit's own lowering already refuses most of these inside a lambda (L002, L012); the
// scan is for the code that is not a lambda: the runtime, a library, a panel, and workbench.js outside its lambdas.

import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { packageFolders } from "../../playground-trial/checker/load.js";

/** What a leg's own code may not reach for: the network, a Node built-in, a dynamic import. @type {Array<[RegExp, string]>} */
export const ENVIRONMENT = [
  [/\bfrom\s+["']node:/, "a Node built-in (node:)"],
  [/\bfrom\s+["'](fs|path|os|child_process|http|https|net|tls|dgram|crypto|worker_threads|vm|zlib|stream|url)["']/, "a Node built-in"],
  [/\brequire\s*\(/, "require"],
  [/\bimport\s*\(/, "a dynamic import"],
  [/\bfetch\s*\(/, "fetch (the network)"],
  [/\bXMLHttpRequest\b|\bWebSocket\b|\bEventSource\b|\bsendBeacon\b|\bimportScripts\b/, "the network"],
  [/\bprocess\.(env|argv|exit|stdout|cwd)\b/, "process (Node's)"],
];

/** R1, everywhere: a call that reads or searches a string's characters. */
export const TEXT_HARD = [
  "split", "charCodeAt", "codePointAt", "charAt", "substring", "substr", "match", "matchAll", "search", "indexOf", "lastIndexOf",
  "replace", "replaceAll", "test", "exec", "fromCharCode", "fromCodePoint", "normalize", "localeCompare",
];
/** R1, in the runtime, a library and workbench.js (a panel may truncate a list for display): more string methods. */
export const TEXT_SOFT = ["slice", "at", "startsWith", "endsWith", "includes", "trim", "trimStart", "trimEnd", "padStart", "padEnd", "toLowerCase", "toUpperCase", "concat"];
/** R1 names that are not method calls. @type {Array<[RegExp, string]>} */
export const TEXT_OTHER = [
  [/\bRegExp\b/, "RegExp"],
  [/\bJSON\s*\.\s*parse\b/, "JSON.parse"],
  [/\bIntl\b|\bTextEncoder\b|\bTextDecoder\b/, "Intl / TextEncoder / TextDecoder"],
  [/(?:[=(,:!&|?{};[]|\breturn)\s*\/(?![/*])(?:[^/\n\\[]|\\.|\[(?:[^\]\\\n]|\\.)*\])+\/[dgimsuvy]*/, "a regular expression literal"],
];

/**
 * The text with comments, string literals and template text blanked to spaces (newlines kept), for scanning.
 * @param {string} text @returns {string}
 */
export function blank(text) {
  let out = "";
  let i = 0;
  const n = text.length;
  /** @param {string} s */
  const fill = (s) => s.replace(/[^\n]/g, " ");
  while (i < n) {
    const c = text[i];
    const d = text[i + 1];
    if (c === "/" && d === "/") { let j = i; while (j < n && text[j] !== "\n") j++; out += fill(text.slice(i, j)); i = j; }
    else if (c === "/" && d === "*") { const j = text.indexOf("*/", i + 2); const e = j === -1 ? n : j + 2; out += fill(text.slice(i, e)); i = e; }
    else if (c === '"' || c === "'") {
      let j = i + 1;
      while (j < n && text[j] !== c && text[j] !== "\n") j += text[j] === "\\" ? 2 : 1;
      out += c + fill(text.slice(i + 1, j)) + (text[j] === c ? c : "");
      i = j + 1;
    } else if (c === "`") {
      let j = i + 1;
      let body = c;
      while (j < n && text[j] !== "`") {
        if (text[j] === "\\") { body += "  "; j += 2; }
        else if (text[j] === "$" && text[j + 1] === "{") {
          let depth = 1;
          let k = j + 2;
          while (k < n && depth > 0) { if (text[k] === "{") depth++; else if (text[k] === "}") depth--; k++; }
          body += "  " + text.slice(j + 2, k - 1) + " ";
          j = k;
        } else { body += text[j] === "\n" ? "\n" : " "; j++; }
      }
      out += body + "`";
      i = j + 1;
    } else { out += c; i++; }
  }
  return out;
}

/** @typedef {{ file: string, text: string, role: "workbench" | "runtime" | "lib" | "module" | "dialect" | "other" }} JsFile */

/** @param {string} p */
const tryRead = (p) => { try { return readFileSync(p, "utf8"); } catch { return ""; } };

/**
 * Every .js file of the leg's package folders and workbench.js, with its role from the manifest.
 * @param {string} dir @returns {JsFile[]}
 */
export function jsFiles(dir) {
  /** @type {JsFile[]} */
  const found = [];
  if (existsSync(join(dir, "workbench.js"))) found.push({ file: "workbench.js", text: tryRead(join(dir, "workbench.js")), role: "workbench" });
  for (const label of packageFolders(dir)) {
    /** @type {any} */
    let manifest = {};
    try { manifest = JSON.parse(tryRead(join(dir, label, "wb-package.json"))); } catch { /* the kit reports a bad manifest */ }
    const role = (/** @type {string} */ rel) => {
      const e = manifest.entry ?? {};
      if (rel === e.runtime) return "runtime";
      if (rel === e.dialect) return "dialect";
      if ((manifest.lib ?? []).includes(rel)) return "lib";
      if ((manifest.modules ?? []).includes(rel)) return "module";
      return "other";
    };
    /** @param {string} rel */
    const walk = (rel) => {
      for (const e of readdirSync(join(dir, label, rel), { withFileTypes: true })) {
        if (e.name.startsWith(".")) continue;
        const p = rel ? `${rel}/${e.name}` : e.name;
        if (e.isDirectory()) walk(p);
        else if (e.name.endsWith(".js")) found.push({ file: `${label}/${p}`, text: tryRead(join(dir, label, p)), role: /** @type {any} */ (role(p)) });
      }
    };
    walk("");
  }
  return found;
}

/**
 * @typedef {{ file: string, line: number, what: string }} Hit
 * The environment hits (ST110) and the R1 hits (ST120) of a leg's files.
 * @param {JsFile[]} files @returns {{ environment: Hit[], text: Hit[] }}
 */
export function scanFiles(files) {
  /** @type {Hit[]} */
  const environment = [];
  /** @type {Hit[]} */
  const text = [];
  for (const f of files) {
    const lines = blank(f.text).split("\n");
    const soft = f.role !== "module";
    lines.forEach((line, i) => {
      for (const [re, what] of ENVIRONMENT) if (re.test(line)) environment.push({ file: f.file, line: i + 1, what });
      for (const m of TEXT_HARD) if (new RegExp(`\\.\\s*${m}\\s*\\(`).test(line)) text.push({ file: f.file, line: i + 1, what: `.${m}(` });
      if (soft) for (const m of TEXT_SOFT) if (new RegExp(`\\.\\s*${m}\\s*\\(`).test(line)) text.push({ file: f.file, line: i + 1, what: `.${m}(` });
      for (const [re, what] of TEXT_OTHER) if (re.test(line)) text.push({ file: f.file, line: i + 1, what });
    });
  }
  return { environment, text };
}
