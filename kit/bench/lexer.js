// The Bench lexer: source text to tokens. It never throws; problems become
// diagnostics and lexing goes on. Newlines are not tokens: each token records
// whether a newline came before it, and the parser decides what that means
// ([settle.lex-brackets], [settle.lex-continuation]).

import { CODES, LineTable, diagnostic } from "./codes.js";

/** @import { Token, StringPart, Diagnostic } from "./tree.js" */

const KEYWORDS = new Set(("bench use as pub fn let var type record enum union if else match for in while break continue return try fail fails inout is none true false core throw catch do guard").split(" "));
const PUNCT3 = ["..<", "..."];
const PUNCT2 = ["..", "<<", ">>", "<=", ">=", "==", "!=", "&&", "||", "??", "?.", "->", "=>", "**", "+=", "-=", "*=", "/=", "%=", "+%", "-%", "*%", "+|", "-|"];
const PUNCT1 = "+-*/%&|^~!<>=.,:;(){}[]?";
/** @type {Record<string, string>} */
const SIMPLE_ESCAPES = { n: "\n", r: "\r", t: "\t", "\\": "\\", '"': '"', "{": "{", "}": "}" };
const FORMAT = /^(,(\.\d+)?|\.\d+)$/;

/** @param {string} c */
const isDigit = (c) => c >= "0" && c <= "9";
/** @param {string} c */
const isIdentStart = (c) => (c >= "a" && c <= "z") || (c >= "A" && c <= "Z") || c === "_";
/** @param {string} c */
const isIdentPart = (c) => isIdentStart(c) || isDigit(c);
/** @param {string} c */
const isHex = (c) => isDigit(c) || (c >= "a" && c <= "f") || (c >= "A" && c <= "F");

/** How deep strings may nest inside interpolations before the scan gives up; the same constant as crates/bench-syntax's lexer. */
const MAX_SCAN_DEPTH = 200;

/** The index after a backslash at `j` and the character it escapes; a newline is not swallowed, so a string never spans lines ([settle.lex-misc]). @param {string} src @param {number} j */
const afterEscape = (src, j) => (src[j + 1] === "\n" ? j + 1 : j + 2);

/** The character after the backslash at `j`, for the "not an escape" message; a newline is left out. @param {string} src @param {number} j */
const escapedText = (src, j) => (src[j + 1] === "\n" ? "" : src[j + 1] ?? "");

/**
 * Lexes `src` (or just the half-open range `[start, end)` of it).
 * @param {string} src
 * @param {{ start?: number, end?: number, lines?: LineTable }} [opts]
 * @returns {{ tokens: Token[], diagnostics: Diagnostic[], lines: LineTable }}
 */
export function lex(src, opts = {}) {
  const lines = opts.lines ?? new LineTable(src);
  const end = opts.end ?? src.length;
  /** @type {Token[]} */
  const tokens = [];
  /** @type {Diagnostic[]} */
  const diagnostics = [];
  let i = opts.start ?? 0;
  let nl = false;
  let lineHasToken = false;
  let newlines = 0;
  /** @type {string[] | null} */
  let doc = null;

  /** @param {string} code @param {string} message @param {string} tip @param {number} s @param {number} e */
  const report = (code, message, tip, s, e) => { diagnostics.push(diagnostic(lines, code, message, tip, s, Math.max(e, s))); };

  /** Finds the end of a string literal starting at the quote `j`, or -1. @param {number} j @param {number} nest */
  function skipString(j, nest) {
    j++;
    while (j < end) {
      const c = src[j];
      if (c === "\\") { j = afterEscape(src, j); continue; }
      if (c === '"') return j + 1;
      if (c === "\n") return -1;
      if (c === "{") {
        const s = scanInterp(j + 1, nest + 1);
        if (!s) return -1;
        j = s.close + 1;
        continue;
      }
      j++;
    }
    return -1;
  }

  /** Finds the end of a char literal starting at the quote `j`, or -1. @param {number} j */
  function skipChar(j) {
    j++;
    if (src[j] === "\\") j = afterEscape(src, j); else j += (src.codePointAt(j) ?? 0) > 0xffff ? 2 : 1;
    return src[j] === "'" ? j + 1 : -1;
  }

  /**
   * Scans `{ ... }` after the open brace: where the expression ends, the format
   * (a `:` at bracket depth 0 starts it, [settle.lex-misc]) and the closing brace.
   * Gives up (null, an unterminated string) past MAX_SCAN_DEPTH strings nested in interpolations,
   * as crates/bench-syntax does: the scan recurses, and the parser's depth cap comes too late.
   * @param {number} j @param {number} nest
   * @returns {{ exprEnd: number, format: { start: number, end: number } | null, close: number } | null}
   */
  function scanInterp(j, nest) {
    if (nest > MAX_SCAN_DEPTH) return null;
    let depth = 0;
    /** @type {number} */
    let exprEnd = -1;
    /** @type {{ start: number, end: number } | null} */
    let format = null;
    while (j < end) {
      const c = src[j];
      if (c === "\n") return null;
      if (c === '"') { j = skipString(j, nest); if (j < 0) return null; continue; }
      if (c === "'") { const k = skipChar(j); if (k < 0) { j++; continue; } j = k; continue; }
      if (c === "(" || c === "[" || c === "{") depth++;
      else if (c === ")" || c === "]") depth--;
      else if (c === "}") {
        if (depth === 0) {
          if (format) format.end = j; else exprEnd = j;
          return { exprEnd: exprEnd < 0 ? format?.start ?? j : exprEnd, format, close: j };
        }
        depth--;
      } else if (c === ":" && depth === 0 && !format) {
        exprEnd = j;
        format = { start: j + 1, end: j + 1 };
      }
      j++;
    }
    return null;
  }

  /**
   * Reads one escape after the backslash at `j`; gives the text and the next index.
   * @param {number} j @param {boolean} inChar
   * @returns {{ text: string, next: number } | null}
   */
  function escape(j, inChar) {
    const c = src[j + 1];
    if (c !== undefined && Object.hasOwn(SIMPLE_ESCAPES, c)) return { text: SIMPLE_ESCAPES[c], next: j + 2 };
    if (inChar && c === "'") return { text: "'", next: j + 2 };
    return null;
  }

  /** @param {number} s */
  function lexString(s) {
    /** @type {StringPart[]} */
    const parts = [];
    let text = "";
    let textStart = s + 1;
    let j = s + 1;
    const flush = (/** @type {number} */ to) => { if (text !== "") parts.push({ kind: "text", value: text, start: textStart, end: to }); text = ""; };
    while (true) {
      const c = src[j];
      if (j >= end || c === "\n" || c === undefined) {
        report(CODES.UNTERMINATED, "This string is not closed.", 'Close it with a " on the same line; a string cannot span lines (use \\n).', s, j);
        flush(j);
        return { parts, next: j };
      }
      if (c === '"') { flush(j); return { parts, next: j + 1 }; }
      if (c === "\\") {
        const e = escape(j, false);
        if (!e) {
          const next = afterEscape(src, j);
          report(CODES.BAD_CHAR, `\\${escapedText(src, j)} is not an escape.`, "Escapes are \\{ \\} \\\" \\\\ \\n \\r \\t.", j, next);
          j = next;
          continue;
        }
        text += e.text;
        j = e.next;
        continue;
      }
      if (c === "{") {
        const sc = scanInterp(j + 1, 0);
        if (!sc) {
          report(CODES.UNTERMINATED, "This { in a string has no matching }.", "Close the interpolation with }, or write \\{ for a literal brace.", j, Math.min(end, j + 1));
          const eol = src.indexOf("\n", j);
          flush(j);
          return { parts, next: eol < 0 || eol > end ? end : eol };
        }
        flush(j);
        /** @type {StringPart} */
        const part = { kind: "expr", start: j + 1, end: sc.exprEnd, open: j, close: sc.close };
        if (sc.format) {
          const f = src.slice(sc.format.start, sc.format.end);
          part.format = f;
          part.formatRange = [sc.format.start, sc.format.end];
          if (!FORMAT.test(f)) report(CODES.BAD_FORMAT, `"${f}" is not a format.`, "A format is :.<n> (decimals), :, (commas) or :,.<n>.", sc.format.start - 1, sc.format.end);
        }
        parts.push(part);
        j = sc.close + 1;
        textStart = j;
        continue;
      }
      if (c === "}") {
        report(CODES.BAD_CHAR, "A lone } in a string.", "Write \\} for a literal brace.", j, j + 1);
        text += c;
        j++;
        continue;
      }
      text += c;
      j++;
    }
  }

  /** @param {Token} t */
  function push(t) {
    t.nl = nl;
    if (doc) t.doc = doc.join("\n");
    doc = null;
    const p = lines.at(t.start);
    t.line = p.line;
    t.column = p.column;
    tokens.push(t);
    nl = false;
    lineHasToken = true;
    newlines = 0;
  }

  while (i < end) {
    const c = src[i];
    if (c === "\n") {
      nl = true;
      lineHasToken = false;
      if (++newlines >= 2) doc = null;
      i++;
      continue;
    }
    if (c === " " || c === "\t" || c === "\r") { i++; continue; }
    if (c === "/" && src[i + 1] === "/") {
      let e = src.indexOf("\n", i);
      if (e < 0 || e > end) e = end;
      if (src[i + 2] === "/" && src[i + 3] !== "/" && !lineHasToken) {
        (doc ??= []).push(src.slice(i + 3, e).replace(/^ /, "").replace(/\r$/, ""));
      }
      newlines = 0;
      i = e;
      continue;
    }
    if (c === "/" && src[i + 1] === "*") {
      const e = src.indexOf("*/", i + 2);
      const stop = e < 0 || e + 2 > end ? end : e + 2;
      report(CODES.BLOCK_COMMENT, "Bench has no block comments.", "Start each comment line with //.", i, stop);
      for (let k = i; k < stop; k++) if (src[k] === "\n") nl = true;
      i = stop;
      continue;
    }
    if (isDigit(c)) {
      const prev = tokens[tokens.length - 1];
      const afterDot = prev !== undefined && prev.kind === "punct" && (prev.text === "." || prev.text === "?.") && prev.end === i;
      const s = i;
      /** @type {Token["kind"]} */
      let kind = "int";
      if (c === "0" && (src[i + 1] === "x" || src[i + 1] === "X") && !afterDot) {
        i += 2;
        while (i < end && isHex(src[i])) i++;
        if (i === s + 2) report(CODES.BAD_NUMBER, "A hexadecimal number needs digits.", "Write 0x followed by hex digits, as 0xd800.", s, i);
      } else {
        while (i < end && isDigit(src[i])) i++;
        if (!afterDot) {
          if (src[i] === "." && isDigit(src[i + 1] ?? "")) {
            kind = "float";
            i++;
            while (i < end && isDigit(src[i])) i++;
          }
          if ((src[i] === "e" || src[i] === "E") && (isDigit(src[i + 1] ?? "") || ((src[i + 1] === "-" || src[i + 1] === "+") && isDigit(src[i + 2] ?? "")))) {
            kind = "float";
            i += 2;
            while (i < end && isDigit(src[i])) i++;
          }
        }
      }
      if (i < end && isIdentPart(src[i])) {
        let e = i;
        while (e < end && isIdentPart(src[e])) e++;
        report(CODES.BAD_NUMBER, `"${src.slice(s, e)}" is not a number.`, "Number literals have no underscores or suffixes; convert by naming the type, as f64(n).", s, e);
        i = e;
      }
      const text = src.slice(s, i);
      push({ kind, text, start: s, end: i, value: Number(text), nl: false, line: 0, column: 0 });
      continue;
    }
    if (isIdentStart(c)) {
      const s = i;
      while (i < end && isIdentPart(src[i])) i++;
      const text = src.slice(s, i);
      push({ kind: KEYWORDS.has(text) ? "kw" : "ident", text, start: s, end: i, nl: false, line: 0, column: 0 });
      continue;
    }
    if (c === '"') {
      const s = i;
      const r = lexString(s);
      i = r.next;
      push({ kind: "string", text: src.slice(s, i), start: s, end: i, parts: r.parts, nl: false, line: 0, column: 0 });
      continue;
    }
    if (c === "'") {
      const s = i;
      let value = "";
      let j = i + 1;
      let ok = true;
      if (src[j] === "\\") {
        const e = escape(j, true);
        if (e) { value = e.text; j = e.next; } else {
          const next = afterEscape(src, j);
          report(CODES.BAD_CHAR, `\\${escapedText(src, j)} is not an escape.`, "Escapes are \\{ \\} \\\" \\' \\\\ \\n \\r \\t.", j, next);
          j = next;
        }
      } else if (j < end && src[j] !== "\n" && src[j] !== "'") {
        const cp = src.codePointAt(j) ?? 0;
        value = String.fromCodePoint(cp);
        j += cp > 0xffff ? 2 : 1;
      } else ok = false;
      if (ok && src[j] === "'") j++;
      else {
        ok = false;
        let k = j;
        while (k < end && src[k] !== "\n" && src[k] !== "'") k++;
        if (src[k] === "'") k++;
        j = k;
        report(CODES.UNTERMINATED, "A Char literal is exactly one code point between quotes.", "Write 'a'; use a String for longer text.", s, j);
      }
      i = j;
      push({ kind: "char", text: src.slice(s, i), start: s, end: i, value, nl: false, line: 0, column: 0 });
      continue;
    }
    const three = src.slice(i, i + 3);
    const two = src.slice(i, i + 2);
    let p = PUNCT3.includes(three) ? three : PUNCT2.includes(two) ? two : PUNCT1.includes(c) ? c : "";
    if (p === "" || i + p.length > end) {
      report(CODES.BAD_CHAR, `Unexpected character ${JSON.stringify(c)}.`, "Remove it; Bench source is ASCII outside strings.", i, i + 1);
      i++;
      continue;
    }
    push({ kind: "punct", text: p, start: i, end: i + p.length, nl: false, line: 0, column: 0 });
    i += p.length;
  }
  push({ kind: "eof", text: "", start: end, end, nl: true, line: 0, column: 0 });
  return { tokens, diagnostics, lines };
}
