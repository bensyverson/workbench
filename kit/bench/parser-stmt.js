// Blocks, statements, `match` bodies and patterns: [lines.statements],
// [settle.lex-brackets], [settle.lex-arms], [settle.patterns].

import { CODES } from "./codes.js";
import { Bail } from "./parser-core.js";
import { parseType } from "./parser-types.js";
import { parseExpr, parseAboveRange, checkElse } from "./parser-expr.js";

/** @import { Parser } from "./parser-core.js" */
/** @import { Block, Stmt, MatchArm, Pattern } from "./tree.js" */

const ASSIGN_OPS = new Set(["=", "+=", "-=", "*=", "/=", "%="]);
/** Operators that cannot start a statement: a line starting with one is a refused continuation. */
const LEADING_OPERATORS = new Set(["&&", "||", "+", "*", "/", "%", "|", "^", "??", "==", "!=", "<=", ">=", "**", "<<", ">>", "+%", "-%", "*%", "+|", "-|"]);

/** A block is a tree level of its own, so it counts toward the depth cap. @param {Parser} p @returns {Block} */
export function parseBlock(p) {
  return p.nested(() => block(p));
}

/** @param {Parser} p @returns {Block} */
function block(p) {
  const start = p.expectP("{").start;
  /** @type {Stmt[]} */
  const stmts = [];
  p.within(true, false, () => {
    while (!p.isP("}") && p.tok.kind !== "eof") {
      const before = p.i;
      const saved = p.save();
      try {
        stmts.push(parseStatement(p));
        endOfStatement(p);
      } catch (e) {
        if (!(e instanceof Bail)) throw e;
        p.restore(saved);
        p.skipLine(before);
        if (p.i === before) p.next();
      }
    }
  });
  p.expectP("}");
  return p.mk("Block", start, { stmts });
}

/** A statement ends at a newline, a `}` or the end ([lines.statements]). @param {Parser} p */
function endOfStatement(p) {
  const t = p.tok;
  if (t.kind === "punct" && t.text === ";") {
    p.error(CODES.SEMICOLON, "Bench has no semicolons.", "Delete the `;`; a newline ends a statement.", t.start, t.end, [{ range: [t.start, t.end], text: "" }]);
    p.next();
    return;
  }
  if (t.nl || t.kind === "eof" || (t.kind === "punct" && t.text === "}")) return;
  if (t.kind === "kw" && t.text === "catch") refuse(p, t, "`catch` does not exist.", "A failure is passed up with `try <call>`, or handled with `match <call> { .ok(v) => … .failed(e) => … }`.");
  p.unexpected("the end of the line", "Start the next statement on a new line; a comma only separates patterns in a match arm.");
}

/** @param {Parser} p @param {import("./tree.js").Token} t @param {string} message @param {string} tip @returns {never} */
function refuse(p, t, message, tip) {
  return p.fail(CODES.REFUSED_WORD, message, tip, t.start, t.end);
}

/** @param {Parser} p @returns {Stmt} */
export function parseStatement(p) {
  return p.nested(() => {
    const t = p.tok;
    if (t.kind === "kw") {
      switch (t.text) {
        case "let": case "var": return parseLet(p);
        case "if": return parseIf(p);
        case "match": return parseMatch(p);
        case "for": return parseFor(p);
        case "while": {
          p.next();
          const cond = parseExpr(p);
          const body = parseBlock(p);
          return p.mk("While", t.start, { cond, body });
        }
        case "break": p.next(); return p.mk("Break", t.start);
        case "continue": p.next(); return p.mk("Continue", t.start);
        case "return": return parseReturn(p);
        case "throw": return refuse(p, t, "`throw` does not exist.", "Return the failure with `fail(<message>)`, in a function marked `fails`.");
        case "catch": case "do": return refuse(p, t, `\`${t.text}\` does not exist.`, "Pass a failure up with `try <call>`, or handle it with `match <call> { .ok(v) => … .failed(e) => … }`.");
        case "guard": return refuse(p, t, "`guard` does not exist.", "Test with `if <x> == none { return … }`; after it `<x>` is plain.");
        case "else": return p.fail(CODES.ELSE_NEWLINE, "`else` must follow `}` on the same line.", "Write `} else {` on one line.", t.start, t.end);
        default: break;
      }
    }
    if (t.kind === "punct" && LEADING_OPERATORS.has(t.text)) {
      p.fail(CODES.LEADING_OPERATOR, `A line cannot start with \`${t.text}\`.`, "End the previous line with the operator to continue the expression.", t.start, t.end);
    }
    const expr = parseExpr(p);
    const op = p.tok;
    if (op.kind === "punct" && ASSIGN_OPS.has(op.text) && !p.brk(op)) {
      p.next();
      const value = parseExpr(p);
      return p.mk("Assign", expr.range[0], { op: op.text, target: expr, value });
    }
    return p.mk("ExprStmt", expr.range[0], { expr });
  });
}

/** @param {Parser} p @returns {any} */
function parseBinding(p) {
  const t = p.tok;
  if (t.kind === "ident") { p.next(); return p.mk("Binding", t.start, { name: t.text }); }
  if (p.isP("(")) {
    p.next();
    /** @type {any[]} */
    const items = [];
    p.within(false, false, () => {
      while (!p.isP(")")) {
        const n = p.expectIdent("a name or `_`");
        items.push(p.mk("Binding", n.start, { name: n.text }));
        if (p.isP(",")) p.next(); else break;
      }
    });
    p.expectP(")");
    return p.mk("TuplePattern", t.start, { items });
  }
  return p.unexpected("a name, `_` or a tuple of names");
}

/** @param {Parser} p @returns {Stmt} */
function parseLet(p) {
  const kw = p.next();
  const pattern = parseBinding(p);
  let declType = null;
  if (p.isP(":")) { p.next(); declType = parseType(p); }
  let value = null;
  if (p.isP("=") && !p.brk()) { p.next(); value = parseExpr(p); }
  return p.mk("Let", kw.start, { mutable: kw.text === "var", pattern, declType, value });
}

/** @param {Parser} p @returns {Stmt} */
function parseReturn(p) {
  const kw = p.next();
  const t = p.tok;
  const none = t.nl || t.kind === "eof" || (t.kind === "punct" && (t.text === "}" || t.text === ")" || t.text === ";"));
  return p.mk("Return", kw.start, { value: none ? null : parseExpr(p) });
}

/** @param {Parser} p @returns {any} */
function parseIf(p) {
  const kw = p.next();
  if (p.isKw("let")) {
    p.fail(CODES.REFUSED_WORD, "`if let` does not exist.", "Test the optional, then use it: `if <x> != none { … }`; inside, `<x>` is plain.", kw.start, p.tok.end);
  }
  const cond = parseExpr(p);
  const then = parseBlock(p);
  let other = null;
  if (p.isKw("else")) {
    checkElse(p);
    p.next();
    other = p.isKw("if") ? p.nested(() => parseIf(p)) : parseBlock(p);
  }
  return p.mk("If", kw.start, { cond, then, else: other });
}

/** @param {Parser} p @returns {Stmt} */
function parseMatch(p) {
  const kw = p.next();
  const subject = parseExpr(p);
  const arms = parseMatchBody(p, false);
  return p.mk("Match", kw.start, { subject, arms });
}

/** @param {Parser} p @returns {Stmt} */
function parseFor(p) {
  const kw = p.next();
  const binding = parseBinding(p);
  p.expectKw("in");
  let iter = parseAboveRange(p);
  if (p.isP("..<")) {
    const start = iter.range[0];
    p.next();
    const end = parseAboveRange(p);
    iter = p.mk("Range", start, { start: iter, end });
  }
  const body = parseBlock(p);
  return p.mk("For", kw.start, { binding, iter, body });
}

/**
 * The `{ arms }` of a match. In an expression an arm is an expression; in a
 * statement it may be a block ([rec.match-expression]).
 * @param {Parser} p @param {boolean} isExpr @returns {MatchArm[]}
 */
export function parseMatchBody(p, isExpr) {
  p.expectP("{");
  /** @type {MatchArm[]} */
  const arms = [];
  p.within(true, true, () => {
    while (!p.isP("}") && p.tok.kind !== "eof") {
      // An arm is a tree level of its own, between the match and its body.
      arms.push(p.nested(() => parseArm(p, isExpr)));
      const t = p.tok;
      if (!(t.nl || (t.kind === "punct" && t.text === "}") || t.kind === "eof")) {
        p.unexpected("a new line", "Match arms are separated by newlines, never commas; a comma only separates the patterns of one arm.");
      }
    }
  });
  p.expectP("}");
  return arms;
}

/** @param {Parser} p @param {boolean} isExpr @returns {MatchArm} */
function parseArm(p, isExpr) {
  const start = p.tok.start;
  const patterns = [parsePattern(p)];
  while (p.isP(",")) { p.next(); patterns.push(parsePattern(p)); }
  if (p.isKw("if")) p.fail(CODES.BAD_PATTERN, "A match arm has no guard.", "Test inside the arm: `.a(x) => if x > 0 { … } else { … }`, or in its block.", p.tok.start, p.tok.end);
  p.expectP("=>");
  if (p.isP("{")) {
    if (isExpr) p.fail(CODES.UNEXPECTED, "An arm of a match expression is an expression, not a block.", "Write one expression, or use a match statement.", p.tok.start, p.tok.end);
    const body = parseBlock(p);
    return p.mk("MatchArm", start, { patterns, body });
  }
  const body = parseExpr(p);
  return p.mk("MatchArm", start, { patterns, body });
}

/** @param {Parser} p @param {string} what @returns {never} */
function badPattern(p, what) {
  return p.fail(CODES.BAD_PATTERN, `${what} is not a pattern.`, "A pattern is `.case(binders)`, `Enum.member`, an int, Char or string literal, or `_`; patterns do not nest.", p.tok.start, p.tok.end);
}

/** @param {Parser} p @returns {Pattern} */
export function parsePattern(p) {
  const t = p.tok;
  const start = t.start;
  if (t.kind === "ident" && t.text === "_") { p.next(); return p.mk("WildcardPattern", start); }
  if (t.kind === "punct" && t.text === ".") {
    p.next();
    return finishCase(p, start, null);
  }
  if (t.kind === "ident" && p.isP(".", 1)) {
    let qualifier = t.text;
    p.next();
    while (p.isP(".") && p.peek(1).kind === "ident" && p.isP(".", 2)) {
      p.next();
      qualifier += "." + p.next().text;
    }
    p.next();
    return finishCase(p, start, qualifier);
  }
  const lit = literalPattern(p);
  if (lit) {
    if (p.isP("..<") || p.isP("...") || p.isP("..")) badPattern(p, "A range");
    return lit;
  }
  if (t.kind === "punct" && t.text === "(") return badPattern(p, "A tuple pattern");
  return badPattern(p, t.kind === "ident" ? `A bare name \`${t.text}\`` : t.kind === "eof" ? "The end of the file" : `\`${t.text}\``);
}

/** @param {Parser} p @returns {Pattern | null} */
function literalPattern(p) {
  const t = p.tok;
  const start = t.start;
  if (t.kind === "int") { p.next(); return p.mk("LiteralPattern", start, { value: p.mk("Int", start, { value: t.value, raw: t.text }) }); }
  if (t.kind === "char") { p.next(); return p.mk("LiteralPattern", start, { value: p.mk("Char", start, { value: t.value }) }); }
  if (t.kind === "string") {
    p.next();
    if ((t.parts ?? []).some((x) => x.kind === "expr")) p.fail(CODES.BAD_PATTERN, "A string pattern has no interpolation.", "Write a plain string literal.", t.start, t.end);
    const parts = (t.parts ?? []).map((x) => p.node("Text", x.start, x.end, { value: x.value }));
    return p.mk("LiteralPattern", start, { value: p.node("String", t.start, t.end, { parts }) });
  }
  if (t.kind === "punct" && t.text === "-" && p.peek(1).kind === "int") {
    p.next();
    const n = p.next();
    return p.mk("LiteralPattern", start, { value: p.mk("Int", start, { value: -(/** @type {number} */ (n.value)), raw: "-" + n.text }) });
  }
  return null;
}

/** After the `.` of a case pattern. @param {Parser} p @param {number} start @param {string | null} qualifier @returns {Pattern} */
function finishCase(p, start, qualifier) {
  const name = p.expectName("a case name after `.`");
  let binders = null;
  if (p.isP("(")) {
    p.next();
    /** @type {any[]} */
    const list = [];
    p.within(false, false, () => {
      while (!p.isP(")")) {
        const b = p.tok;
        if (b.kind !== "ident") badPattern(p, p.isP(".") ? "A nested pattern" : `\`${b.text}\``);
        p.next();
        let local = b.text;
        if (p.isP(":")) {
          p.next();
          if (p.tok.kind !== "ident") badPattern(p, p.isP(".") ? "A nested pattern" : `\`${p.tok.text}\``);
          local = p.next().text;
        }
        list.push(p.mk("Binder", b.start, { field: b.text, local }));
        if (p.isP(",")) p.next(); else break;
      }
    });
    p.expectP(")");
    binders = list;
  }
  return p.mk("CasePattern", start, { qualifier, name: name.text, binders });
}
