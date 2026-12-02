// Lowering the CPU tier's constructs (project/2026-11-27-cpu-tier-draft.md, section 1): `while` and `do…while`, a `for`
// Bench cannot bound, and the heap's push, pop and item store. Each records its need (needs.js); in a Bench slot
// kit/parse has already refused the loops (S101) and the heap ones are refused here (L012).

import { RUN_TIME } from "../ir/verify-rules.js";
import { optional, holdsUnknown, widenLiterals, showType } from "../ir/types.js";
import { expr, test, check, bad, spanOf, seq, computed } from "./expr.js";
import { effect, statement } from "./stmt.js";
import { settle } from "./numeric.js";
import { addNeed, listToChange, firstPush, pendingRead } from "./needs.js";

/** @import * as AST from "../parse/ast.js" */
/** @import { Expr, Stmt } from "../ir/ir.js" */
/** @import { Lowerer } from "./lowerer.js" */

/**
 * `while (test) body` and `do body while (test)`: a `while` node (with `do` for the second). The test is read each
 * pass, so one that needs statements of its own (an assignment inside it) is L012.
 * @param {Lowerer} L @param {AST.WhileStatement | AST.DoWhileStatement} node
 */
export function loopStatement(L, node) {
  const isDo = node.type === "DoWhileStatement";
  addNeed(L, "loop", node, isDo ? "has a do…while loop" : "has a while loop");
  /** @param {() => void} f */
  const lowerTest = (f) => {
    const mark = L.out.length;
    f();
    if (L.out.length > mark) {
      L.error("L012", node.test, "This loop's test needs statements of its own, which would run only once.", "Compute the value inside the loop and test a local: while (going) { …; going = <test>; }.");
      L.out.length = mark;
    }
  };
  /** @type {Expr} */
  let cond = bad(node.test);
  /** @type {Stmt[]} */
  let body = [];
  if (isDo) {
    body = L.capture(() => statement(L, node.body)).stmts;
    lowerTest(() => { cond = test(L, node.test); });
  } else {
    lowerTest(() => { cond = test(L, node.test); });
    body = L.capture(() => statement(L, node.body)).stmts;
  }
  L.emit({ k: "while", test: cond, body, ...(isDo ? { do: /** @type {const} */ (true) } : {}), span: spanOf(node) });
}

/**
 * A `for` Bench cannot bound, in the CPU tier: `for (let <name> = <start>; <test>; <update>)` with a number counter
 * and an update that assigns locals. Its bound is `run time`: the step budget ends it.
 * @param {Lowerer} L @param {AST.ForStatement} node
 */
export function runTimeFor(L, node) {
  const init = node.init;
  const d = init?.type === "VariableDeclaration" && init.kind === "let" && init.declarations.length === 1 ? init.declarations[0] : null;
  if (!d || d.id.type !== "Identifier" || !d.init) {
    L.error("L012", node, "This for loop's start is not one counter, `let <name> = <number>`.", "Declare one counter in the loop, or write it as a while loop.");
    return;
  }
  const id = d.id.name;
  addNeed(L, "loop", node, "has a for loop Bench cannot bound");
  L.scoped(() => {
    const counter = L.environment.numberType ?? "f64";
    const start = check(L, /** @type {AST.Expression} */ (d.init), counter, `'${id}'`);
    const name = L.declare(id, counter, "let");
    const mark = L.out.length;
    const cond = node.test ? test(L, node.test) : L.ex({ k: "bool", v: true, t: "bool", span: spanOf(node) });
    if (L.out.length > mark) {
      L.error("L012", /** @type {AST.Node} */ (node.test), "This loop's test needs statements of its own, which would run only once.", "Compute the value inside the loop and test a local, or write it as a while loop.");
      return;
    }
    const update = node.update ? L.capture(() => effect(L, /** @type {AST.Expression} */ (node.update))).stmts : [];
    if (update.some((u) => u.k !== "set")) {
      L.error("L012", /** @type {AST.Node} */ (node.update), "This loop's update does more than assign locals.", "Do the work at the end of the body, and keep the update to i++, i--, i += n or i = <value>.");
      return;
    }
    const body = L.capture(() => statement(L, node.body)).stmts;
    L.emit({ k: "for", name, init: start, test: cond, update, body, bound: RUN_TIME, span: spanOf(node) });
  });
}

/** Whether `node` is `<list>.push(<value>)` (not a Dialect's own `push` member). @param {Lowerer} L @param {AST.Expression} node @returns {boolean} */
export function isPush(L, node) {
  return node.type === "CallExpression" && node.callee.type === "MemberExpression" && !node.callee.computed && /** @type {AST.Identifier} */ (node.callee.property).name === "push" && !L.environment.list?.push;
}

/**
 * A helper pushes onto the list its parameter `owner` holds: the first item type so pushed is recorded for the callers
 * (`sigs.methods[…].pushes`), so an empty list a caller hands there takes its item type from this push.
 * @param {Lowerer} L @param {string} owner @param {AST.Expression} node @param {Expr} [lowered]  the value, when it was lowered already
 */
function learnPush(L, owner, node, lowered) {
  if (L.paramPushes.has(owner)) return;
  const v = lowered ?? settle(L, expr(L, node));
  if (v.t !== "unknown" && !holdsUnknown(v.t)) L.paramPushes.set(owner, widenLiterals(v.t));
}

/**
 * The receiver of a push or pop: an empty list still waiting for its first push is its binding, read without the
 * pending-read refusal; anything else is lowered as usual.
 * @param {Lowerer} L @param {AST.Expression} obj
 * @returns {{ pending: any } | { recv: Expr }}
 */
function receiver(L, obj) {
  const b = obj.type === "Identifier" ? /** @type {any} */ (L.lookup(obj.name)) : null;
  if (b?.pendingList) return { pending: b };
  return { recv: expr(L, obj) };
}

/**
 * `xs.push(v)` as a statement: one value onto a growable, mutable list. The first push onto an empty list gives it its
 * item type.
 * @param {Lowerer} L @param {AST.CallExpression} node
 */
export function pushStatement(L, node) {
  const callee = /** @type {AST.MemberExpression} */ (node.callee);
  const args = /** @type {AST.Expression[]} */ (node.arguments);
  const r = receiver(L, callee.object);
  if ("recv" in r && !(typeof r.recv.t === "object" && "list" in r.recv.t)) {
    // A parameter nothing has typed yet (pass one, before a caller hands it a list) still tells its callers what it is pushed.
    const named = r.recv.k === "local" && args.length === 1 && L.locals.find((l) => l.name === /** @type {any} */ (r.recv).name)?.kind === "param" ? /** @type {any} */ (r.recv).name : null;
    if (r.recv.t === "unknown") {
      // Nothing has typed this receiver yet (a parameter before its caller's list is known, or a list already reported):
      // lowering it as a value would report the push as a value, which it is not. Say nothing; the cause reports itself.
      if (named) learnPush(L, named, args[0]);
      return;
    }
    const text = L.src.slice(callee.object.range[0], callee.object.range[1]);
    L.error("L003", callee.object, `push needs a list, but '${text}' is ${showType(r.recv.t)}.`, "Push onto a list: xs.push(v);");
    return; }
  if (args.length !== 1) { L.error("L015", node, `push takes one value here, not ${args.length}.`, "Push one item per call: xs.push(v);"); return; }
  if ("pending" in r) {
    if (!L.cpu) return;
    const v = settle(L, expr(L, args[0]));
    if (v.t === "unknown") return;
    if (holdsUnknown(v.t)) {
      // The empty list inside the value would have to take its type from this list, whose type comes from this value.
      const [from, to] = spanOf(args[0]);
      firstPush(L, r.pending, v.t); // only so later reads of the list are not a second report of the same mistake
      for (const l of L.pendingLists) if (l.span && l.span[0] >= from && l.span[1] <= to) L.pendingLists.delete(l);
      L.error("L003", args[0], `'${/** @type {AST.Identifier} */ (callee.object).name}' is an empty list whose item type comes from its first push, and this item holds an empty list with no item type either.`, `Give the first item a value in its list: push({ kids: [<first item>] }) or push [<first item>] first; an empty list can follow once the list has its item type.`);
      return;
    }
    // A string literal's own type is an enum of that one literal, which no other literal joins: the list holds str.
    const item = widenLiterals(v.t);
    firstPush(L, r.pending, item);
    L.emit({ k: "push", name: r.pending.name, value: v, span: spanOf(node) });
    return;
  }
  const target = listToChange(L, callee.object, r.recv, node, "a push");
  const owner = r.recv.k === "local" && L.locals.find((l) => l.name === /** @type {any} */ (r.recv).name)?.kind === "param" ? /** @type {any} */ (r.recv).name : null;
  if (!target) { if (owner) learnPush(L, owner, args[0]); return; }
  const value = check(L, args[0], target.t.list, "a push onto this list");
  if (owner) learnPush(L, owner, args[0], value);
  L.emit({ k: "push", name: target.name, value, span: spanOf(node) });
}

/**
 * `xs.pop()`: the last item of a growable, mutable list, taken off it, possibly empty.
 * @param {Lowerer} L @param {AST.CallExpression} node
 * @returns {Expr | null}  null when it is not a list's pop
 */
export function popCall(L, node) {
  const callee = /** @type {AST.MemberExpression} */ (node.callee);
  const r = receiver(L, callee.object);
  if ("pending" in r) { pendingRead(L, callee.object, /** @type {AST.Identifier} */ (callee.object).name); return bad(node); }
  if (!(typeof r.recv.t === "object" && "list" in r.recv.t)) return null;
  if (node.arguments.length) { L.error("L015", node, "pop takes no arguments.", "Write xs.pop()."); return bad(node); }
  const target = listToChange(L, callee.object, r.recv, node, "a pop");
  if (!target) return bad(node);
  return L.ex({ k: "pop", name: target.name, t: optional(target.t.list), span: spanOf(node) });
}

/** `xs.push(v)` used as a value, which the CPU tier does not lower. @param {Lowerer} L @param {AST.Node} node */
export function pushAsValue(L, node) {
  // The push still tells a caller what the list holds, so the one mistake is not also reported there as a read before any push.
  const callee = /** @type {AST.MemberExpression} */ (/** @type {AST.CallExpression} */ (node).callee);
  const args = /** @type {AST.Expression[]} */ (/** @type {AST.CallExpression} */ (node).arguments);
  const local = callee.object.type === "Identifier" ? L.locals.find((l) => l.name === /** @type {AST.Identifier} */ (callee.object).name) : null;
  if (local?.kind === "param" && local.t === "unknown" && args.length === 1) learnPush(L, local.name, args[0]);
  L.error("L012", node, "This push is used as a value (the new length), which is not lowered: a push is a statement. An arrow with an expression body, a `return`, a `const` or a call argument all use it.", "Push on its own line, then read the length on the next: { xs.push(v); return xs.length; }.");
  return bad(node);
}

/**
 * `xs[i] = v` in the CPU tier: an item store on a growable, mutable list, evaluated list, index, value; an index
 * outside the list traps. Only `=` is lowered, and only as a statement.
 * @param {Lowerer} L @param {AST.AssignmentExpression} node @param {boolean} wantValue
 * @returns {Expr}
 */
export function setItem(L, node, wantValue) {
  const target = /** @type {AST.MemberExpression} */ (node.left);
  if (node.operator !== "=" || wantValue) {
    L.error("L012", node, node.operator !== "=" ? `An item store with '${node.operator}' is not lowered.` : "An item store is lowered as a statement only.", "Read the item into a local, then store: const v = xs[i] ?? 0; xs[i] = v + 1;");
    return bad(node);
  }
  const of = expr(L, /** @type {AST.Expression} */ (target.object));
  if (!(typeof of.t === "object" && "list" in of.t)) { computed(L, of, target); return bad(node); }
  const list = listToChange(L, /** @type {AST.Expression} */ (target.object), of, target, "an item store");
  if (!list) return bad(node);
  const ofLocal = L.ex({ k: "local", name: list.name, t: list.t, span: of.span });
  const [index, value] = seq(L, [() => check(L, /** @type {AST.Expression} */ (target.property), "f64", "a list index"), () => check(L, node.right, list.t.list, "an item of this list")]);
  L.emit({ k: "setItem", of: ofLocal, index, value, span: spanOf(node) });
  return bad(node);
}

