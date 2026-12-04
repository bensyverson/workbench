// @ts-nocheck: these tests probe a dynamic tree and print it; the code under test is checked.
// Shared by the parser tests: parse a snippet and print its tree as one line.
import assert from "node:assert/strict";
import { parseBench } from "../parser.js";

/** Parses `body` after the edition line. */
export const file = (body) => parseBench("bench 1\n" + body);

/** The tree of `body`, asserting it parsed with no diagnostics. */
export function tree(body) {
  const r = file(body);
  assert.ok(r.ok, JSON.stringify(r.diagnostics.map((d) => `${d.code} ${d.message} @${d.loc.start.line}:${d.loc.start.column}`)));
  assert.deepEqual(r.diagnostics, []);
  return r.tree;
}

export const decl = (body) => tree(body).decls[0];

/** The diagnostic codes `body` gives, in order. */
export const codes = (body) => file(body).diagnostics.map((d) => d.code);

/** The statements of a function body written as `body`. */
export const stmts = (body) => tree(`fn f() {\n${body}\n}`).decls[0].body.stmts;

/** The expression `src`, from `let x = <src>` inside a function. */
export function expr(src) {
  const s = stmts(`let x = ${src}`)[0];
  return s.value;
}

/** Diagnostic codes for an expression snippet. */
export const exprCodes = (src) => codes(`fn f() {\nlet x = ${src}\n}`);

/** An expression as an s-expression string, to test precedence and shape compactly. */
export function sx(n) {
  if (n === null || n === undefined) return "_";
  switch (n.type) {
    case "Int": case "Float": return n.raw;
    case "String": return JSON.stringify(n.parts.map((p) => (p.type === "Text" ? p.value : `{${sx(p.expr)}${p.format ? ":" + p.format : ""}}`)).join(""));
    case "Char": return `'${n.value}'`;
    case "Bool": return String(n.value);
    case "None": return "none";
    case "Ident": return n.name;
    case "Binary": return `(${n.op} ${sx(n.left)} ${sx(n.right)})`;
    case "Unary": return `(${n.op} ${sx(n.operand)})`;
    case "Try": return `(try ${sx(n.operand)})`;
    case "Paren": return `(paren ${sx(n.expr)})`;
    case "Member": return `(${n.optional ? "?." : "."} ${sx(n.object)} ${n.name})`;
    case "Call": return `(call ${sx(n.callee)}${n.args.map((a) => " " + (a.label ? a.label + ":" : "") + (a.inout ? "&" : "") + sx(a.value)).join("")})`;
    case "Index": return `(idx ${sx(n.object)} ${sx(n.index)}${n.default ? " default:" + sx(n.default) : ""})`;
    case "Dot": return n.args ? `(.${n.name}${n.args.map((a) => " " + (a.label ? a.label + ":" : "") + sx(a.value)).join("")})` : `.${n.name}`;
    case "AnonRecord": return `(.(${n.args.map((a) => (a.label ? a.label + ":" : "") + sx(a.value)).join(" ")}))`;
    case "Is": return `(is ${sx(n.operand)} ${px(n.pattern)})`;
    case "Lambda": return `(fn (${n.params.map((p) => p.name).join(" ")}) ${n.body.type === "Block" ? "{block}" : sx(n.body)})`;
    case "List": return `[${n.items.map(sx).join(" ")}]`;
    case "Map": return `[${n.entries.map((e) => sx(e.key) + ":" + sx(e.value)).join(" ")}]`;
    case "Tuple": return `(tuple ${n.items.map(sx).join(" ")})`;
    case "Fail": return `(fail ${sx(n.arg)})`;
    case "IfExpr": return `(if ${sx(n.cond)} ${sx(n.then)} ${sx(n.else)})`;
    case "Collection": return `(new ${tx(n.collectionType)})`;
    case "MatchExpr": return `(match ${sx(n.subject)} ${n.arms.map((a) => a.patterns.map(px).join(",") + "=>" + sx(a.body)).join(" ")})`;
    case "Range": return `(.. ${sx(n.start)} ${sx(n.end)})`;
    default: return `<${n.type}>`;
  }
}

/** A pattern as text. */
export function px(p) {
  switch (p.type) {
    case "CasePattern": return `${p.qualifier ? p.qualifier : ""}.${p.name}${p.binders ? "(" + p.binders.map((b) => (b.field === b.local ? b.local : `${b.field}:${b.local}`)).join(" ") + ")" : ""}`;
    case "LiteralPattern": return sx(p.value);
    case "WildcardPattern": return "_";
    default: return `<${p.type}>`;
  }
}

/** A type as text. */
export function tx(t) {
  switch (t.type) {
    case "NamedType": return (t.qualifier ? t.qualifier + "." : "") + t.name;
    case "OptionalType": return tx(t.inner) + "?";
    case "ListType": return `[${tx(t.elem)}${t.max ? " max " + sx(t.max) : ""}]`;
    case "MapType": return `[${tx(t.key)}: ${tx(t.value)}]`;
    case "SetType": return `Set<${tx(t.elem)}>`;
    case "TupleType": return `(${t.items.map(tx).join(", ")})`;
    case "FuncType": return `(${t.params.map(tx).join(", ")}) -> ${t.ret ? tx(t.ret) : "()"}${t.fails ? " fails" + (t.failType ? " " + tx(t.failType) : "") : ""}`;
    default: return `<${t.type}>`;
  }
}

/** Every node (any object with a `type` string) under `n`. */
export function* nodes(n) {
  if (Array.isArray(n)) { for (const x of n) yield* nodes(x); return; }
  if (n && typeof n === "object") {
    if (typeof n.type === "string") yield n;
    for (const [k, v] of Object.entries(n)) if (k !== "loc" && k !== "range") yield* nodes(v);
  }
}

/** Edges from the File node to the deepest node of a parsed tree; the cap on this is [decide.too-big]. */
export function treeDepth(root) {
  const levels = (n) => {
    if (Array.isArray(n)) return Math.max(0, ...n.map(levels));
    if (!n || typeof n !== "object") return 0;
    let below = 0;
    for (const [k, v] of Object.entries(n)) if (k !== "loc" && k !== "range") below = Math.max(below, levels(v));
    return (typeof n.type === "string" ? 1 : 0) + below;
  };
  return levels(root) - 1;
}
