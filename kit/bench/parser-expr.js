// Expressions, by [decide.precedence]: binary levels by precedence climbing, then
// `**`, prefix and postfix forms, and the primaries.

import { CODES } from "./codes.js";
import { lex } from "./lexer.js";
import { Parser } from "./parser-core.js";
import { parseType } from "./parser-types.js";
import { parseBlock, parseMatchBody, parsePattern } from "./parser-stmt.js";

/** @import { Expr, Arg, Token } from "./tree.js" */

// Tighter binds higher. Level numbers in the spec run the other way (1 is tightest).
const PREC_CMP = 3;
const PREC_RANGE = 4;
const PREC_COALESCE = 5;
/** @type {Record<string, number>} */
const BINARY = {
  "||": 1, "&&": 2,
  "==": PREC_CMP, "!=": PREC_CMP, "<": PREC_CMP, "<=": PREC_CMP, ">": PREC_CMP, ">=": PREC_CMP, "is": PREC_CMP,
  "..<": PREC_RANGE, "??": PREC_COALESCE,
  "+": 6, "-": 6, "+%": 6, "-%": 6, "+|": 6, "-|": 6, "|": 6, "^": 6,
  "*": 7, "/": 7, "%": 7, "*%": 7, "&": 7,
  "<<": 8, ">>": 8,
};
const ARITHMETIC = new Set(["+", "-", "+%", "-%", "+|", "-|", "|", "^", "*", "/", "%", "*%", "&", "<<", ">>"]);
const COMPARE = new Set(["==", "!=", "<", "<=", ">", ">="]);

/** @param {Parser} p @returns {Expr} */
export function parseExpr(p) {
  return parseBinary(p, 1);
}

/** The level `..<` is parsed at by `for` itself. @param {Parser} p @returns {Expr} */
export function parseAboveRange(p) {
  return parseBinary(p, PREC_RANGE + 1);
}

/** A binary level has no frame of its own: its operands' frames host the levels, and each operator is a link counted in `height`. Only `??`, which recurses on its right, nests. @param {Parser} p @param {number} min @returns {any} */
function parseBinary(p, min) {
  {
    const measured = p.measure(() => parsePow(p));
    let left = measured.value;
    let height = measured.reached;
    while (true) {
      const t = p.tok;
      if (p.brk(t)) return left;
      if (t.kind === "punct" && t.text === "..") p.fail(CODES.BARE_RANGE, "There is no `..` without `<`.", "Write `a ..< b` for a range that leaves the end out.", t.start, t.end);
      if (t.kind === "punct" && t.text === "...") p.fail(CODES.STAGE2, "`...` ranges are module syntax, which is stage 2.", "Stage 1 parses the core language only; use `..<` in a for loop.", t.start, t.end);
      const op = t.text;
      const prec = (t.kind === "punct" || (t.kind === "kw" && op === "is")) && Object.hasOwn(BINARY, op) ? BINARY[op] : 0;
      if (prec === 0 || prec < min) return left;
      if (op === "..<") p.fail(CODES.RANGE_OUTSIDE_FOR, "`..<` is a range only in a for loop.", "Write `for i in a ..< b { … }`.", t.start, t.end);
      if (prec === PREC_CMP && ((left.type === "Binary" && COMPARE.has(left.op)) || left.type === "Is")) {
        p.fail(CODES.NON_ASSOCIATIVE, "Comparisons do not chain.", "Parenthesize one side, or join two comparisons with && .", t.start, t.end);
      }
      p.next();
      const start = left.range[0];
      if (op === "is") {
        const pattern = parsePattern(p);
        height = p.link(height, p.depth + 2, start);
        left = p.mk("Is", start, { operand: left, pattern });
        continue;
      }
      // The right operand sits one level below the new node; `??`'s frame already is that level.
      const coalesce = op === "??";
      const r = p.measure(() => (coalesce ? p.nested(() => parseBinary(p, prec)) : parseBinary(p, prec + 1)));
      const right = r.value;
      height = p.link(height, coalesce ? r.reached : r.reached + 1, start);
      left = p.mk("Binary", start, { op, left, right });
      if (op === "??" && (isArithmetic(left.left) || isArithmetic(right))) {
        p.error(CODES.COALESCE_ARITHMETIC, "`??` next to arithmetic needs parentheses.", "Write `(a ?? b) + c` or `a ?? (b + c)`.", left.range[0], left.range[1]);
      }
    }
  }
}

/** @param {any} n */
const isArithmetic = (n) => n.type === "Binary" && ARITHMETIC.has(n.op);

/** `**` is right-associative and binds looser than the prefix operators ([decide.precedence]). @param {Parser} p @returns {any} */
function parsePow(p) {
  const base = parsePrefix(p);
  const t = p.tok;
  if (!(t.kind === "punct" && t.text === "**") || p.brk(t)) return base;
  if (base.type === "Unary" && base.op === "-") {
    p.fail(CODES.NEGATED_POWER, "A minus directly on a `**` base is unclear.", "Write `-(2 ** 2)` or `(-2) ** 2`.", base.range[0], t.end);
  }
  p.next();
  const right = p.nested(() => parsePow(p));
  return p.mk("Binary", base.range[0], { op: "**", left: base, right });
}

/** @param {Parser} p @returns {any} */
function parsePrefix(p) {
  return p.nested(() => {
    const t = p.tok;
    if (t.kind === "kw" && t.text === "try") {
      p.next();
      return p.mk("Try", t.start, { operand: parsePrefix(p) });
    }
    if (t.kind === "punct" && (t.text === "-" || t.text === "!" || t.text === "~")) {
      p.next();
      const n = p.tok;
      if (t.text === "-" && (n.kind === "int" || n.kind === "float")) {
        const after = p.peek(1);
        const postfix = after.kind === "punct" && [".", "?.", "[", "(", "**"].includes(after.text);
        if (!postfix) {
          p.next();
          const raw = "-" + n.text;
          return p.mk(n.kind === "int" ? "Int" : "Float", t.start, { value: -(/** @type {number} */ (n.value)), raw });
        }
      }
      return p.mk("Unary", t.start, { op: t.text, operand: parsePrefix(p) });
    }
    return parsePostfix(p);
  });
}

/** True when the line the current `.` starts is a new match arm, not a chain ([settle.lex-arms]). @param {Parser} p */
function looksLikeArm(p) {
  let k = 1;
  const name = p.peek(k);
  if (name.kind !== "ident" && name.kind !== "kw") return false;
  k++;
  if (p.isP("(", k)) {
    let depth = 0;
    for (; p.peek(k).kind !== "eof"; k++) {
      if (p.isP("(", k)) depth++;
      else if (p.isP(")", k) && --depth === 0) { k++; break; }
    }
  }
  return p.isP("=>", k) || p.isP(",", k);
}

/** @param {Parser} p @returns {any} */
function parsePostfix(p) {
  const measured = p.measure(() => parsePrimary(p));
  let e = measured.value;
  let height = measured.reached;
  while (true) {
    const t = p.tok;
    if (t.kind !== "punct") return e;
    if (t.text === "." || t.text === "?.") {
      if (t.nl && p.sig && p.arm && looksLikeArm(p)) return e;
      p.next();
      const name = p.tok;
      if (name.kind !== "ident" && name.kind !== "kw" && name.kind !== "int") p.unexpected("a field name after `.`");
      p.next();
      height = p.link(height, 0, e.range[0]);
      e = p.mk("Member", e.range[0], { object: e, name: name.text, optional: t.text === "?." });
      continue;
    }
    if (p.brk(t)) return e;
    if (t.text === "(") {
      p.next();
      const m = p.measure(() => parseArgs(p));
      height = p.link(height, m.reached, e.range[0]);
      e = p.mk("Call", e.range[0], { callee: e, args: m.value });
      continue;
    }
    if (t.text === "[") {
      p.next();
      const m = p.measure(() => p.within(false, false, () => {
        const index = parseExpr(p);
        let dflt = null;
        if (p.isP(",")) {
          p.next();
          if (!(p.tok.kind === "ident" && p.tok.text === "default" && p.isP(":", 1))) p.unexpected("`default:`");
          p.next();
          p.next();
          dflt = parseExpr(p);
        }
        return { index, dflt };
      }));
      const parts = m.value;
      p.expectP("]");
      height = p.link(height, m.reached, e.range[0]);
      e = p.mk("Index", e.range[0], { object: e, index: parts.index, default: parts.dflt });
      continue;
    }
    return e;
  }
}

/** After the `(` of a call: arguments up to and including `)`. @param {Parser} p @returns {Arg[]} */
export function parseArgs(p) {
  /** @type {Arg[]} */
  const args = [];
  p.within(false, false, () => {
    while (!p.isP(")")) {
      const start = p.tok.start;
      let inout = false;
      if (p.isP("&")) { p.next(); inout = true; }
      let label = null;
      const t = p.tok;
      if ((t.kind === "ident" || (t.kind === "kw" && t.text === "else")) && p.isP(":", 1)) {
        label = t.text;
        p.next();
        p.next();
      }
      // The argument is a tree level between the call and its value.
      const value = p.nested(() => parseExpr(p));
      args.push(p.mk("Arg", start, { label, inout, value }));
      if (p.isP(",")) p.next(); else break;
    }
  });
  p.expectP(")");
  return args;
}

/** Whether the `(` at the cursor opens a lambda: its `)` is followed by `=>` or `->` ([settle.parse-forms]). @param {Parser} p */
function isLambdaAhead(p) {
  let depth = 0;
  for (let k = 0; p.peek(k).kind !== "eof"; k++) {
    if (p.isP("(", k)) depth++;
    else if (p.isP(")", k) && --depth === 0) return p.isP("=>", k + 1) || p.isP("->", k + 1);
  }
  return false;
}

/** @param {Parser} p @returns {any} */
function parseLambda(p) {
  const start = p.next().start;
  /** @type {any[]} */
  const params = [];
  p.within(false, false, () => {
    while (!p.isP(")")) {
      const t = p.expectIdent("a parameter name");
      let paramType = null;
      // The parameter is a tree level between the lambda and its type.
      if (p.isP(":")) { p.next(); paramType = p.nested(() => parseType(p)); }
      params.push(p.mk("LambdaParam", t.start, { name: t.text, paramType }));
      if (p.isP(",")) p.next(); else break;
    }
  });
  p.expectP(")");
  let ret = null;
  if (p.isP("->")) { p.next(); ret = parseType(p); }
  p.expectP("=>");
  const body = p.isP("{") ? parseBlock(p) : parseExpr(p);
  return p.mk("Lambda", start, { params, ret, body });
}

/** @param {Parser} p @param {Token} t @returns {any} */
function parseString(p, t) {
  p.next();
  /** @type {any[]} */
  const parts = [];
  for (const part of t.parts ?? []) {
    if (part.kind === "text") {
      parts.push(p.node("Text", part.start, part.end, { value: part.value }));
      continue;
    }
    const sub = lex(p.src, { start: part.start, end: part.end, lines: p.lines });
    p.diagnostics.push(...sub.diagnostics);
    const sp = new Parser(p.src, sub.tokens, p.lines, p.diagnostics);
    sp.sig = false;
    sp.depth = p.depth;
    sp.peak = p.peak;
    if (sub.tokens[0].kind === "eof") p.fail(CODES.UNEXPECTED, "An interpolation is empty.", "Put an expression between the braces, or write \\{ for a brace.", part.open ?? part.start, (part.close ?? part.end) + 1);
    let expr;
    try {
      // The interpolation is a tree level between the string and its expression.
      expr = sp.nested(() => {
        const e = parseExpr(sp);
        if (sp.tok.kind !== "eof") sp.unexpected("`}` to end the interpolation");
        return e;
      });
    } finally {
      p.peak = Math.max(p.peak, sp.peak);
    }
    parts.push(p.node("Interp", part.open ?? part.start, (part.close ?? part.end) + 1, { expr, format: part.format ?? null }));
  }
  return p.node("String", t.start, t.end, { parts });
}

/** @param {Parser} p @returns {any} */
function parsePrimary(p) {
  const t = p.tok;
  const start = t.start;
  switch (t.kind) {
    case "int": p.next(); return p.mk("Int", start, { value: t.value, raw: t.text });
    case "float": p.next(); return p.mk("Float", start, { value: t.value, raw: t.text });
    case "char": p.next(); return p.mk("Char", start, { value: t.value });
    case "string": return parseString(p, t);
    case "ident":
      if (t.text === "_") p.fail(CODES.UNEXPECTED, "`_` is the wildcard, not a value.", "Name the value, or leave it out.", t.start, t.end);
      if (t.text === "Set" && p.isP("<", 1)) return parseCollection(p);
      p.next();
      return p.mk("Ident", start, { name: t.text });
    case "kw": return parseKeywordPrimary(p, t);
    case "punct": return parsePunctPrimary(p, t);
    default: return p.unexpected("an expression");
  }
}

/** @param {Parser} p @param {Token} t @returns {any} */
function parseKeywordPrimary(p, t) {
  const start = t.start;
  switch (t.text) {
    case "true": case "false": p.next(); return p.mk("Bool", start, { value: t.text === "true" });
    case "none": p.next(); return p.mk("None", start);
    case "core": p.next(); return p.mk("Ident", start, { name: "core" });
    case "fail": {
      p.next();
      p.expectP("(");
      const arg = p.within(false, false, () => parseExpr(p));
      p.expectP(")");
      return p.mk("Fail", start, { arg });
    }
    case "if": return parseIfExpr(p);
    case "match": {
      p.next();
      const subject = parseExpr(p);
      const arms = parseMatchBody(p, true);
      return p.mk("MatchExpr", start, { subject, arms });
    }
    default: return p.unexpected("an expression");
  }
}

/** @param {Parser} p @param {Token} t @returns {any} */
function parsePunctPrimary(p, t) {
  const start = t.start;
  switch (t.text) {
    case "(": return isLambdaAhead(p) ? parseLambda(p) : parseParen(p);
    case "[": return isCollectionAhead(p) ? parseCollection(p) : parseListOrMap(p);
    case ".": {
      p.next();
      if (p.isP("(")) {
        p.next();
        const args = parseArgs(p);
        return p.mk("AnonRecord", start, { args });
      }
      const name = p.expectName("a case or member name after `.`");
      let args = null;
      if (p.isP("(") && !p.brk()) { p.next(); args = parseArgs(p); }
      return p.mk("Dot", start, { name: name.text, args });
    }
    case "...": return p.fail(CODES.STAGE2, "`...` is module syntax, which is stage 2.", "Stage 1 parses the core language only.", t.start, t.end);
    default: return p.unexpected("an expression");
  }
}

/** @param {Parser} p @returns {any} */
function parseParen(p) {
  const start = p.next().start;
  const r = p.within(false, false, () => {
    if (p.isP(")")) p.fail(CODES.UNEXPECTED, "`()` is not a value.", "Leave it out; a function that returns nothing returns no value.", start, p.tok.end);
    const first = parseExpr(p);
    if (!p.isP(",")) return { first, items: null };
    const items = [first];
    while (p.isP(",")) {
      p.next();
      if (p.isP(")")) break;
      items.push(parseExpr(p));
    }
    return { first, items };
  });
  p.expectP(")");
  return r.items ? p.mk("Tuple", start, { items: r.items }) : p.mk("Paren", start, { expr: r.first });
}

/** `[T]()`: a `]` followed by `()` ([settle.parse-forms]). @param {Parser} p */
function isCollectionAhead(p) {
  let depth = 0;
  for (let k = 0; p.peek(k).kind !== "eof"; k++) {
    if (p.isP("[", k)) depth++;
    else if (p.isP("]", k) && --depth === 0) return p.isP("(", k + 1) && p.isP(")", k + 2);
  }
  return false;
}

/** An empty-collection constructor: `[T]()`, `[K: V]()`, `Set<T>()`. @param {Parser} p @returns {any} */
function parseCollection(p) {
  const start = p.tok.start;
  const collectionType = parseType(p);
  p.expectP("(");
  p.expectP(")");
  return p.mk("Collection", start, { collectionType });
}

/** @param {Parser} p @returns {any} */
function parseListOrMap(p) {
  const start = p.next().start;
  const r = p.within(false, false, () => {
    /** @type {any[]} */
    const items = [];
    /** @type {any[]} */
    const entries = [];
    while (!p.isP("]")) {
      const first = parseExpr(p);
      if (p.isP(":") && items.length === 0) {
        p.next();
        entries.push({ key: first, value: parseExpr(p) });
      } else items.push(first);
      if (p.isP(",")) p.next(); else break;
    }
    return { items, entries };
  });
  p.expectP("]");
  return r.entries.length > 0 ? p.mk("Map", start, { entries: r.entries }) : p.mk("List", start, { items: r.items });
}

/** `if` as an expression: one expression per branch, and an else ([settle.branch-values]). @param {Parser} p @returns {any} */
function parseIfExpr(p) {
  const start = p.next().start;
  const cond = parseExpr(p);
  const then = parseBranch(p);
  if (!p.isKw("else")) p.fail(CODES.UNEXPECTED, "An if expression needs its else.", "Write `if c { a } else { b }`.", p.tok.start, p.tok.end);
  checkElse(p);
  p.next();
  const other = p.isKw("if") ? p.nested(() => parseIfExpr(p)) : parseBranch(p);
  return p.mk("IfExpr", start, { cond, then, else: other });
}

/** @param {Parser} p @returns {Expr} */
function parseBranch(p) {
  p.expectP("{");
  const e = p.within(false, false, () => parseExpr(p));
  p.expectP("}");
  return e;
}

/** `else` must follow `}` on the same line ([settle.lex-continuation]). @param {Parser} p */
export function checkElse(p) {
  const t = p.tok;
  if (t.nl) p.error(CODES.ELSE_NEWLINE, "`else` must follow `}` on the same line.", "Write `} else {` on one line.", t.start, t.end);
}
