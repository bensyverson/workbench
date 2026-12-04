// Bench's front door: source text to a syntax tree. The lexer is lexer.js; the
// grammar is split by concern into parser-types, -expr, -stmt and -decl.

import { CODES, LineTable, diagnostic } from "./codes.js";
import { lex } from "./lexer.js";
import { Bail, Parser } from "./parser-core.js";
import { parseFile } from "./parser-decl.js";

/** @import { ParseResult, Diagnostic } from "./tree.js" */

/**
 * Parses one Bench file. Never throws for bad input: problems come back as
 * diagnostics, and `tree` holds whatever parsed (best effort) even when `ok` is false.
 * @param {string} src
 * @returns {ParseResult}
 */
export function parseBench(src) {
  const lexed = lex(src);
  /** @type {Diagnostic[]} */
  const diagnostics = [];
  const p = new Parser(src, lexed.tokens, lexed.lines, diagnostics);
  /** @type {any} */
  let tree;
  try {
    tree = parseFile(p);
  } catch (e) {
    if (!(e instanceof Bail) && !(e instanceof RangeError)) throw e;
    if (e instanceof RangeError) {
      diagnostics.push(diagnostic(new LineTable(src), CODES.TOO_DEEP, "This is nested too deeply to parse.", "Break this into smaller pieces with `let`.", 0, src.length));
    }
    tree = p.node("File", 0, src.length, { edition: null, uses: [], decls: [] });
  }
  const all = [...lexed.diagnostics, ...diagnostics].sort((a, b) => a.range[0] - b.range[0]);
  return { ok: all.every((d) => d.severity !== "error"), tree, diagnostics: all };
}
