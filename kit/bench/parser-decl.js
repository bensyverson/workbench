// The file and its declarations: [lines.edition], [lines.imports], [lines.pub],
// [lines.constants], [lines.alias], [rec.record], [rec.enum], [rec.union], [fn.declaration].

import { CODES } from "./codes.js";
import { Bail } from "./parser-core.js";
import { parseType } from "./parser-types.js";
import { parseExpr } from "./parser-expr.js";
import { parseBlock } from "./parser-stmt.js";

/** @import { Parser } from "./parser-core.js" */
/** @import { BenchFile, Use, Decl } from "./tree.js" */

/** Module syntax: stage 2 ([lines.imports] and the modules draft). */
const STAGE2_WORDS = new Set(["name", "builder", "language", "file"]);
const DECL_STARTS = new Set(["fn", "pub", "record", "enum", "union", "type", "let", "var", "use"]);

/** @param {Parser} p @returns {BenchFile} */
export function parseFile(p) {
  const first = p.tok;
  let edition = null;
  if (p.isKw("bench")) {
    p.next();
    const n = p.tok;
    if (n.kind === "int") {
      p.next();
      edition = /** @type {number} */ (n.value);
      if (edition !== 1) p.error(CODES.EDITION, `Edition ${n.text} is not known.`, "This parser reads `bench 1`.", n.start, n.end);
    } else p.error(CODES.EDITION, "The edition line needs a number.", "The first line is `bench 1`.", first.start, n.start);
    if (first.line !== 1) p.error(CODES.EDITION, "`bench 1` must be the first line of the file.", "Move the edition line to the top.", first.start, first.end);
  } else {
    p.error(CODES.EDITION, "The first line of every file is `bench 1`.", "Add `bench 1` as the first line.", first.start, first.end, [{ range: [0, 0], text: "bench 1\n" }]);
  }
  /** @type {Use[]} */
  const uses = [];
  /** @type {Decl[]} */
  const decls = [];
  while (p.tok.kind !== "eof") {
    const before = p.i;
    const saved = p.save();
    try {
      if (p.isKw("use")) {
        const u = parseUse(p);
        if (decls.length > 0) p.error(CODES.USE_FIRST, "A `use` comes before every other declaration.", "Move it up, right after `bench 1`.", u.range[0], u.range[1]);
        uses.push(u);
      } else decls.push(parseDecl(p));
    } catch (e) {
      if (!(e instanceof Bail)) throw e;
      p.restore(saved);
      recover(p, before);
    }
  }
  const end = p.tokens[p.tokens.length - 1].end;
  return p.node("File", 0, end, { edition, uses, decls });
}

/** Skips to the next line that starts a declaration, past any braces. @param {Parser} p @param {number} before */
function recover(p, before) {
  let depth = 0;
  for (let k = before; k < p.i; k++) {
    const t = p.tokens[k];
    if (t.kind === "punct" && t.text === "{") depth++;
    else if (t.kind === "punct" && t.text === "}") depth = Math.max(0, depth - 1);
  }
  if (p.i === before) p.next();
  while (p.tok.kind !== "eof") {
    const t = p.tok;
    if (depth <= 0 && t.nl && t.kind === "kw" && DECL_STARTS.has(t.text)) return;
    if (t.kind === "punct" && t.text === "{") depth++;
    else if (t.kind === "punct" && t.text === "}") depth--;
    p.next();
  }
}

/** @param {Parser} p @returns {Use} */
function parseUse(p) {
  const start = p.next().start;
  const s = p.tok;
  if (s.kind !== "string") p.unexpected('a quoted file or package name, as `use "geo.bench" { f }`');
  p.next();
  if ((s.parts ?? []).some((x) => x.kind === "expr")) p.fail(CODES.UNEXPECTED, "A use path has no interpolation.", "Write a plain string.", s.start, s.end);
  const path = (s.parts ?? []).map((x) => x.value).join("");
  /** @type {any[] | null} */
  let names = null;
  if (p.isP("{") && !p.tok.nl) {
    p.next();
    names = [];
    p.within(false, false, () => {
      while (!p.isP("}")) {
        const n = p.expectIdent("a name");
        let as = null;
        if (p.isKw("as")) { p.next(); as = p.expectIdent("a new name after `as`").text; }
        names?.push({ name: n.text, as, range: [n.start, p.lastEnd] });
        if (p.isP(",")) p.next(); else break;
      }
    });
    p.expectP("}");
  }
  return p.mk("Use", start, { path, isFile: path.endsWith(".bench"), names });
}

/** @param {Parser} p @returns {Decl} */
function parseDecl(p) {
  const doc = p.tok.doc ?? null;
  const start = p.tok.start;
  let pub = false;
  if (p.isKw("pub")) { p.next(); pub = true; }
  const t = p.tok;
  if (t.kind === "ident" && STAGE2_WORDS.has(t.text)) {
    p.fail(CODES.STAGE2, `\`${t.text}\` declarations are module syntax, which is stage 2.`, "Stage 1 parses the core language only (fn, record, enum, union, type, let).", t.start, t.end);
  }
  if (t.kind !== "kw") return p.unexpected("a declaration (fn, record, enum, union, type or let)");
  const head = { pub, doc };
  switch (t.text) {
    case "fn": return parseFn(p, start, head);
    case "record": return parseRecord(p, start, head);
    case "enum": return parseEnum(p, start, head);
    case "union": return parseUnion(p, start, head);
    case "type": {
      p.next();
      const name = p.expectIdent("a type name").text;
      p.expectP("=");
      return p.mk("AliasDecl", start, { name, ...head, aliasOf: parseType(p) });
    }
    case "let": {
      p.next();
      const name = p.expectIdent("a constant name").text;
      let declType = null;
      if (p.isP(":")) { p.next(); declType = parseType(p); }
      p.expectP("=");
      return p.mk("ConstDecl", start, { name, ...head, declType, value: parseExpr(p) });
    }
    case "var": return p.fail(CODES.TOP_LEVEL_VAR, "There are no top-level `var`s.", "Use `let NAME: T = value` for a constant, or pass state in as a parameter.", t.start, t.end);
    default: return p.unexpected("a declaration (fn, record, enum, union, type or let)");
  }
}

/** A type followed by `in` is a module range, `f64 in a...b`. @param {Parser} p */
function noRange(p) {
  if (p.isKw("in")) p.fail(CODES.STAGE2, "A range on a field, `f64 in a...b`, is module syntax, which is stage 2.", "Stage 1 parses the core language only.", p.tok.start, p.tok.end);
}

/** @param {Parser} p @param {number} start @param {{ pub: boolean, doc: string | null }} head @returns {Decl} */
function parseFn(p, start, head) {
  p.next();
  const name = p.expectIdent("a function name").text;
  /** @type {string[]} */
  const typeParams = [];
  if (p.isP("<")) {
    p.next();
    while (!p.isP(">")) {
      typeParams.push(p.expectIdent("a type parameter name").text);
      if (p.isP(",")) p.next(); else break;
    }
    p.expectP(">");
  }
  p.expectP("(");
  /** @type {any[]} */
  const params = [];
  p.within(false, false, () => {
    while (!p.isP(")")) {
      const n = p.expectIdent("a parameter name");
      p.expectP(":");
      let inout = false;
      if (p.isKw("inout")) { p.next(); inout = true; }
      // The parameter is a tree level between the function and its type and default.
      const { paramType, dflt } = p.nested(() => {
        const paramType = parseType(p);
        noRange(p);
        let dflt = null;
        if (p.isP("=")) { p.next(); dflt = parseExpr(p); }
        return { paramType, dflt };
      });
      params.push(p.mk("Param", n.start, { name: n.text, paramType, inout, default: dflt }));
      if (p.isP(",")) p.next(); else break;
    }
  });
  p.expectP(")");
  let ret = null;
  if (p.isP("->")) { p.next(); ret = parseType(p); }
  let fails = null;
  if (p.isKw("fails")) {
    p.next();
    fails = { errorType: p.isP("{") ? null : parseType(p) };
  }
  const body = parseBlock(p);
  return p.mk("FnDecl", start, { name, ...head, typeParams, params, ret, fails, body });
}

/** `name: Type [= default]`. @param {Parser} p @returns {any} */
function parseField(p) {
  const n = p.expectName("a field name");
  p.expectP(":");
  // The field is a tree level between its owner and its type and default.
  const { fieldType, dflt } = p.nested(() => {
    const fieldType = parseType(p);
    noRange(p);
    let dflt = null;
    if (p.isP("=")) { p.next(); dflt = parseExpr(p); }
    return { fieldType, dflt };
  });
  return p.mk("Field", n.start, { name: n.text, fieldType, default: dflt });
}

/** Items up to the closing `}` or `)`, separated by commas. @template T @param {Parser} p @param {string} close @param {() => T} item @returns {T[]} */
function list(p, close, item) {
  /** @type {T[]} */
  const out = [];
  p.within(false, false, () => {
    while (!p.isP(close)) {
      out.push(item());
      if (p.isP(",")) p.next(); else break;
    }
  });
  p.expectP(close);
  return out;
}

/** @param {Parser} p @param {number} start @param {{ pub: boolean, doc: string | null }} head @returns {Decl} */
function parseRecord(p, start, head) {
  p.next();
  const name = p.expectIdent("a record name").text;
  p.expectP("{");
  const fields = list(p, "}", () => parseField(p));
  return p.mk("RecordDecl", start, { name, ...head, fields });
}

/** @param {Parser} p @param {number} start @param {{ pub: boolean, doc: string | null }} head @returns {Decl} */
function parseEnum(p, start, head) {
  p.next();
  const name = p.expectIdent("an enum name").text;
  p.expectP("{");
  const members = list(p, "}", () => {
    const m = p.expectName("a member name");
    return p.mk("EnumMember", m.start, { name: m.text });
  });
  return p.mk("EnumDecl", start, { name, ...head, members });
}

/** @param {Parser} p @param {number} start @param {{ pub: boolean, doc: string | null }} head @returns {Decl} */
function parseUnion(p, start, head) {
  p.next();
  const name = p.expectIdent("a union name").text;
  p.expectP("{");
  const cases = list(p, "}", () => {
    const c = p.expectName("a case name");
    let fields = [];
    if (p.isP("(")) { p.next(); 
      // The case is a tree level between the union and its fields.
      fields = p.nested(() => list(p, ")", () => parseField(p)));
    }
    return p.mk("UnionCase", c.start, { name: c.text, fields });
  });
  return p.mk("UnionDecl", start, { name, ...head, cases });
}
