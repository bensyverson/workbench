// Type syntax: [types.table], [list.type], [decide.function-type-unit], [fail.function-types].

import { CODES } from "./codes.js";

/** @import { Parser } from "./parser-core.js" */
/** @import { TypeNode } from "./tree.js" */

/** @param {Parser} p @returns {TypeNode} */
export function parseType(p) {
  return p.nested(() => {
    const start = p.tok.start;
    const measured = p.measure(() => parseAtom(p));
    let t = measured.value;
    let height = measured.reached;
    // `T??` is two optionals; the checker refuses a nested one ([decide.no-nested-optional]).
    // Each `?` is a link of a chain, so it counts toward the cap ([decide.too-big]).
    while ((p.isP("?") || p.isP("??")) && !p.tok.nl) {
      const q = p.next();
      height = p.link(height, 0, start);
      t = p.mk("OptionalType", start, { inner: t });
      if (q.text === "??") {
        height = p.link(height, 0, start);
        t = p.mk("OptionalType", start, { inner: t });
      }
    }
    return t;
  });
}

/** True when a type could start at the current token. @param {Parser} p */
export function startsType(p) {
  const t = p.tok;
  return (t.kind === "ident" || (t.kind === "punct" && (t.text === "[" || t.text === "("))) && !t.nl;
}

/** Consumes one `>`, splitting a `>>` that closes nested type arguments ([settle.lex-misc]). @param {Parser} p */
export function expectCloseAngle(p) {
  const t = p.tok;
  if (p.isP(">")) { p.next(); return; }
  if (p.isP(">>")) {
    p.tokens[p.i] = { ...t, text: ">", start: t.start + 1 };
    p.lastEnd = t.start + 1;
    return;
  }
  p.unexpected("`>`");
}

/** @param {Parser} p @returns {any} */
function parseAtom(p) {
  const t = p.tok;
  const start = t.start;
  if (t.kind === "ident") {
    if (t.text === "Set" && p.isP("<", 1)) {
      p.next();
      p.next();
      const elem = parseType(p);
      expectCloseAngle(p);
      return p.mk("SetType", start, { elem });
    }
    p.next();
    let qualifier = null;
    let name = t.text;
    while (p.isP(".") && p.peek(1).kind === "ident") {
      p.next();
      qualifier = qualifier === null ? name : `${qualifier}.${name}`;
      name = p.next().text;
    }
    return p.mk("NamedType", start, { name, qualifier });
  }
  if (t.kind === "punct" && t.text === "[") return parseBracketType(p);
  if (t.kind === "punct" && t.text === "(") return parseParenType(p);
  return p.unexpected("a type", "Write a type such as int, [String] or (int) -> bool.");
}

/** @param {Parser} p @returns {any} */
function parseBracketType(p) {
  const start = p.next().start;
  const inner = p.within(false, false, () => {
    const first = parseType(p);
    if (p.isP(":")) {
      p.next();
      return { kind: "map", first, second: parseType(p) };
    }
    if (p.tok.kind === "ident" && p.tok.text === "max") {
      p.next();
      const m = p.tok;
      if (m.kind === "int") { p.next(); return { kind: "list", first, max: p.mk("Int", m.start, { value: m.value, raw: m.text }) }; }
      if (m.kind === "ident") { p.next(); return { kind: "list", first, max: p.mk("Ident", m.start, { name: m.text }) }; }
      p.unexpected("a number or a constant after `max`");
    }
    return { kind: "list", first, max: null };
  });
  p.expectP("]");
  return inner.kind === "map"
    ? p.mk("MapType", start, { key: inner.first, value: inner.second })
    : p.mk("ListType", start, { elem: inner.first, max: inner.max });
}

/** `(T, U)` is a tuple; `(T) -> R` is a function. @param {Parser} p @returns {any} */
function parseParenType(p) {
  const start = p.next().start;
  /** @type {TypeNode[]} */
  const items = [];
  p.within(false, false, () => {
    while (!p.isP(")")) {
      items.push(parseType(p));
      if (p.isP(",")) p.next(); else break;
    }
  });
  p.expectP(")");
  if (!p.isP("->")) {
    if (items.length >= 2) return p.mk("TupleType", start, { items });
    return p.fail(CODES.UNEXPECTED, items.length === 0 ? "`()` is not a type here." : "A parenthesized single type is not a type.",
      "A tuple has two or more types, `(int, f64)`; a function type is `(int) -> bool`, and one returning nothing is `(int) -> ()`.", start, p.lastEnd);
  }
  p.next();
  let ret = null;
  if (p.isP("(") && p.isP(")", 1)) { p.next(); p.next(); } else ret = parseType(p);
  let fails = false;
  let failType = null;
  if (p.isKw("fails")) {
    p.next();
    fails = true;
    if (startsType(p)) failType = parseType(p);
  }
  return p.mk("FuncType", start, { params: items, ret, fails, failType });
}
