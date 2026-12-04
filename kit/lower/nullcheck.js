// Lowering an explicit null check (an optional on one side of `==`, `!=`, `===` or `!==` and `null` or
// `undefined` on the other), and the tips that get past a possibly-empty value. A check tests emptiness only,
// so an optional number holding 0 or a date at the epoch (stored as 0) is present, and a loose one narrows a
// `const` local as truthiness does (see `nullFacts`).
//
// Each form keeps its JavaScript meaning, since emitted code must do what the source does:
// - `x != null` (or `undefined`) matches both empty values; it lowers to `present`, `x == null` to `not(present)`,
//   and it is the null check that narrows.
// - `x !== null` lowers to `ne(x, null)` as before, and narrows nothing: the core itself gives undefined for an
//   empty value (`find` with no match, an index past a known length, an an absent optional struct
//   key), for which `!== null` is true. (62bec66 narrowed an optional primitive by it, trusting the
//   Dialect to give null; that premise was wrong, since the empty values above come from the core, not the Dialect.)
// - `x !== undefined` is refused: the kit's empty value is null, for which it is true.

import { assignable, showType, eitherOmits } from "../ir/types.js";
import { binary, describe, exprMaybeEmpty, spanOf } from "./expr.js";

/** @import * as AST from "../parse/ast.js" */
/** @import { Expr, Type } from "../ir/ir.js" */
/** @import { Lowerer } from "./lowerer.js" */

/** @typedef {{ value: AST.Expression, emptyNode: AST.Expression, present: boolean, loose: boolean, undef: boolean }} NullCheck */

const OPERATORS = new Set(["===", "==", "!==", "!="]);

/**
 * Whether `n` spells an empty value: the literal `null`, or `undefined` where no local shadows it.
 * @param {Lowerer} L
 * @param {AST.Node} n
 */
const empty = (L, n) => (n.type === "Literal" && n.value === null) || isUndefined(L, n);

/** @param {Lowerer} L @param {AST.Node} n */
const isUndefined = (L, n) => n.type === "Identifier" && n.name === "undefined" && !L.lookup("undefined");

/**
 * The parts of `node` if it is a null check: the side that is not empty, whether a true result means
 * present, and how it compares. Null for any other expression, including one with both sides empty.
 * @param {Lowerer} L
 * @param {AST.Node} node
 * @returns {NullCheck | null}
 */
export function nullCheckOf(L, node) {
  if (node.type !== "BinaryExpression" || !OPERATORS.has(node.operator)) return null;
  const left = empty(L, node.left), right = empty(L, node.right);
  if (left === right) return null;
  const [value, emptyNode] = left ? [node.right, node.left] : [node.left, node.right];
  return { value, emptyNode, present: node.operator.startsWith("!"), loose: node.operator.length === 2, undef: isUndefined(L, emptyNode) };
}


/**
 * Lowers a null check (see `nullCheckOf`). A side that is not optional falls to the general equality
 * rules with a null literal in place of the empty value, so their refusals are unchanged.
 * @param {Lowerer} L
 * @param {AST.BinaryExpression} node
 * @param {NullCheck} check
 * @returns {Expr}
 */
export function nullCheck(L, node, check) {
  const span = spanOf(node);
  const v = exprMaybeEmpty(L, check.value);
  const isOpt = typeof v.t === "object" && "opt" in v.t;
  if (isOpt && check.undef && !check.loose) {
    const src = L.src.slice(check.value.range[0], check.value.range[1]);
    L.error("L003", node, `'${node.operator} undefined' is ${check.present ? "true" : "false"} for null, the empty value here.`, `Use ${src} ${check.present ? "!=" : "=="} null, which matches undefined as well and narrows.`);
    return L.ex({ k: "null", t: "unknown", span });
  }
  if (!isOpt && check.undef && v.t !== "unknown" && v.t !== "null") {
    L.error("L003", node, `${describe(v.t)} and undefined can never be equal.`, "This value is never empty: drop the check.");
    return L.ex({ k: "bool", v: !check.present, t: "bool", span });
  }
  if (!isOpt || !check.loose) {
    const nothing = L.ex({ k: "null", t: "null", span: spanOf(check.emptyNode) });
    return check.value === node.left ? binary(L, node.operator, v, nothing, node) : binary(L, node.operator, nothing, v, node);
  }
  const present = L.ex({ k: "op", op: "present", args: [v], t: "bool", span });
  return check.present ? present : L.ex({ k: "op", op: "not", args: [present], t: "bool", span });
}

/**
 * What a null check proves when it is true or false: the optional `const` local it shows present, if any.
 * @param {Lowerer} L
 * @param {NullCheck} check
 * @returns {{ yes: string[], no: string[] } | null}  Null when `check` is not about a local.
 */
export function nullFacts(L, check) {
  if (check.value.type !== "Identifier") return null;
  const b = L.lookup(check.value.name);
  const key = b ? (b.kind === "const" && typeof b.t === "object" && "opt" in b.t ? b.name : null) : optionalGlobal(L, check.value.name);
  if (key === null || !check.loose) return { yes: [], no: [] };
  return check.present ? { yes: [key], no: [] } : { yes: [], no: [key] };
}

/**
 * The narrowing key of an optional global (an Event input's record, null in a slot called without one: ruling 6,
 * 2026-11-26), or null. A lambda cannot assign a global, so a check on one holds like one on a `const` local; the
 * key cannot meet a local's name.
 * @param {Lowerer} L @param {string} name @returns {string | null}
 */
export function optionalGlobal(L, name) {
  const g = Object.hasOwn(L.environment.globals, name) ? L.environment.globals[name] : undefined;
  return g && typeof g === "object" && "opt" in g ? `global ${name}` : null;
}

// The tips. Each names a fix that lowers: only a `const` local (or an optional global) narrows, so a check of any
// other expression (a member, an item, a parameter, a `let`) must bind it to a const first.

/** @param {Lowerer} L @param {AST.Node | { span: [number, number] }} at */
const textOf = (L, at) => L.src.slice(...("range" in at ? at.range : at.span));

/**
 * Whether a null check of the name `text` narrows it.
 * @param {Lowerer} L @param {string} text
 */
function narrows(L, text) {
  if (!/^[A-Za-z_$][\w$]*$/.test(text)) return false;
  const b = L.lookup(text);
  return b ? b.kind === "const" : optionalGlobal(L, text) !== null;
}

/** A check of `text` that narrows, and the name that is present after it. @param {Lowerer} L @param {string} text */
const checked = (L, text) => (narrows(L, text) ? { name: text, check: `if (${text} != null)` } : { name: "found", check: `const found = ${text}; if (found != null)` });

/**
 * L008: a possibly-empty value whose member is read.
 * @param {Lowerer} L @param {AST.Node} node  the possibly-empty expression
 */
export function presentTip(L, node) {
  const text = textOf(L, node);
  if (narrows(L, text)) {
    const returns = L.decl.returns;
    if (returns === "void" || (returns === "infer" && L.slot.kind === "method")) return `Check it first: if (${text} == null) return;`;
    if (returns !== "infer") return `Check it first: if (${text} == null) return <value>;`;
    return `Check it first, and use it inside: if (${text} != null) { … }`;
  }
  return `Only a const narrows, so bind it and check that: const found = ${text}; if (found != null) { … read found … }`;
}

/**
 * An operand that may be empty: the check is the loose `!= null`, the one that narrows, since the core gives undefined
 * for some empty values (`find` with no match, an index past the end, an absent key) and `!== null` is true for it.
 * @param {Lowerer} L @param {AST.Node} node
 */
export function emptyOperandTip(L, node) {
  const text = textOf(L, node);
  const to = /^(Identifier|MemberExpression|CallExpression)$/.test(node.type) ? text : `(${text})`;
  const { name, check } = checked(L, text);
  // parenthesized, since the tip stands where an operand did: pasted bare, `a ?? <default> + 1` adds to the default
  return `${text} may be empty: give a default, (${to} ?? <default>), or check it first, ${check} { … use ${name} … }, which matches null and undefined both.`;
}

/**
 * L003 where `++`, `--` or a compound assignment changes a possibly-empty target. A default cannot be written on the
 * target itself, so the tip writes the update out as a plain assignment.
 * @param {Lowerer} L @param {AST.Node} node @param {AST.Node} target @param {string} op  as written: `++`, `+=`
 * @param {Type} t  the target's possibly-empty type @param {AST.Node | null} right  what is combined, null for a step of one
 */
export function emptyTarget(L, node, target, op, t, right) {
  const x = textOf(L, target);
  const by = right ? textOf(L, right) : "1";
  const rhs = /^[\w$.]+$/.test(by) ? by : `(${by})`;
  const inner = typeof t === "object" && "opt" in t ? t.opt : t;
  const needs = right ? "a value" : showType(inner);
  L.error("L003", right ? node : target, `This is ${showType(t)}, but '${op}' needs ${needs}.`,
    `${x} may be empty, and its default cannot be written on the target of '${op}'; write the update out as its own statement: ${x} = (${x} ?? <default>) ${op.slice(0, right ? -1 : 1)} ${rhs};`);
}

/**
 * L003 where a possibly-empty value stands and the value it may hold would fit; null for any other mismatch.
 * @param {Lowerer} L @param {AST.Node} node @param {Type} got @param {Type} expected
 */
export function orDefault(L, node, got, expected) {
  return typeof got === "object" && "opt" in got && assignable(got.opt, expected) ? emptyOperandTip(L, node) : null;
}

/**
 * L003 where a record that may leave keys out stands for one that has them; null for any other mismatch.
 * @param {string} text @param {Type} got @param {Type} expected
 */
export function recordTip(text, got, expected) {
  if (typeof got !== "object" || !("struct" in got) || typeof expected !== "object" || !("struct" in expected)) return null;
  const needed = (got.optional ?? []).filter((k) => !expected.optional?.includes(k) && Object.hasOwn(expected.struct, k) && !assignable("null", expected.struct[k]));
  if (!needed.length || !assignable({ ...got, optional: got.optional?.filter((k) => !needed.includes(k)) }, expected)) return null;
  const given = needed.map((k) => `${k}: ${text}.${k} ?? <default>`).join(", ");
  return `${needed.map((k) => `'${k}'`).join(", ")} may be absent from this value: write the record out with each key given, as { …, ${given} }.`;
}

/**
 * Whether `t` is a record two or more of the union's records join into: each fits it, and they differ from it only in
 * which keys may be left out.
 * @param {Type} t @param {Type} union
 */
export function chosenBetween(t, union) {
  if (typeof t !== "object" || !("struct" in t) || typeof union !== "object" || !("union" in union)) return false;
  return union.union.filter((m) => assignable(m, t) && eitherOmits(m, t) !== null).length >= 2;
}

/**
 * L003 where a record joined from two of a union's records (possibly empty, or in a list) stands for the union; null
 * for any other mismatch.
 * @param {Type} got @param {Type} expected @returns {string | null}
 */
export function chosenTip(got, expected) {
  if (typeof got === "object" && "opt" in got) return chosenTip(got.opt, expected);
  if (typeof expected !== "object") return null;
  if ("opt" in expected) return chosenTip(got, expected.opt);
  if (typeof got !== "object") return null;
  if ("list" in expected) return "list" in got ? chosenTip(got.list, expected.list) : null;
  if (!("union" in expected) || !("struct" in got)) return null;
  if (!chosenBetween(got, expected)) return null;
  return "This record was chosen between records of the union where nothing asked for the union (a const or let, or a helper's returns), so it became one record that may leave out either's keys, which is neither. Choose where the union is needed: write <test> ? <first record> : <second record> right there, or in the slot, if (<test>) { return <first record>; } return <second record>;";
}

/**
 * L003 where a list or struct is taken apart (a pattern, a for…of) and the value may be empty; null otherwise.
 * @param {Lowerer} L @param {Expr} value @param {"list" | "struct"} wanted
 * @param {AST.Node} [pattern]  the pattern taking it apart; one inside the value's span is part of an outer pattern,
 *   so the value has no expression of its own to name
 */
export function takenEmptyTip(L, value, wanted, pattern) {
  const t = value.t;
  if (typeof t !== "object" || !("opt" in t) || typeof t.opt !== "object" || !(wanted in t.opt)) return null;
  if (pattern && pattern.range[0] >= value.span[0] && pattern.range[1] <= value.span[1]) {
    // a field of an outer { … } is named by its key; a list pattern's item and a loop's binding have no key
    const how = value.k === "field" ? "bind that part to a name first, const { <key>: found } = …;" : "put a name where this part stands, found, in the list pattern or loop binding;";
    return `It may be empty, so ${how} then check it: if (found != null) { … take found apart … }`;
  }
  const { name, check } = checked(L, textOf(L, value));
  return `It may be empty, so check it first: ${check} { … take ${name} apart … }`;
}
