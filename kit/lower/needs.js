// The CPU tier's needs (project/2026-11-27-cpu-tier-draft.md, section 2): the CPU-only features a lambda uses, each
// recorded once with its first span, summed through the helpers it calls, and, in a Bench slot, refused with the code
// Bench always had and a message naming the tier (S101 is kit/parse's; L007 and L012 here; L019 for a call chain into
// a CPU-only helper; L020 for changing a read-only list).

import { growable, holdsGrowable, holdsUnknown, showType, widenLiterals } from "../ir/types.js";
import { HELPER_OWNER } from "./codes.js";

/** @import * as AST from "../parse/ast.js" */
/** @import { Expr, Type, Span, NeedKind, Stmt } from "../ir/ir.js" */
/** @import { Lowerer } from "./lowerer.js" */
/** @import { NeedSite, Signatures } from "./environment.js" */

/** The sentence a Bench refusal of a CPU-only feature ends with. @param {Lowerer} L */
export const benchNote = (L) => (L.slot.kind === "helper" ? " It makes this helper CPU-only, and no tier: \"cpu\" slot calls it, so it runs Bench." : " It makes this lambda CPU-only, and this slot runs Bench.");

/** The tip's tail for a Bench refusal. */
const CPU_TIP = "or run it in a slot the Dialect declares tier: \"cpu\"";

/** Whether `L` lowers a Bench slot's own lambda (not a helper, method or constant, which have no tier of their own). @param {Lowerer} L */
export const benchSlot = (L) => !L.cpu && L.slot.kind !== "helper" && L.slot.kind !== "method" && L.slot.kind !== "const";

/**
 * Records a need, the first of its kind only.
 * @param {Lowerer} L @param {NeedKind} need @param {{ range: [number, number] } | Span} at
 * @param {string} what  how the message names it: `has a while loop`, `calls itself`
 * @param {string} [via]  the callee it came through
 */
export function addNeed(L, need, at, what, via) {
  if (L.needs.some((n) => n.need === need)) return;
  const span = /** @type {Span} */ (Array.isArray(at) ? [at[0], at[1]] : [at.range[0], at.range[1]]);
  L.needs.push({ need, span, ...(via ? { via } : {}), line: L.lines.at(span[0]).line, what });
}

/**
 * A CPU-only feature: recorded in the CPU tier, else refused with Bench's `code` and the tier named. Returns whether
 * lowering may go on with it.
 * @param {Lowerer} L @param {NeedKind} need @param {{ range: [number, number] }} at @param {string} what
 * @param {import("./codes.js").LowerCode} code @param {string} message @param {string} tip
 */
export function cpuOnly(L, need, at, what, code, message, tip) {
  if (L.cpu) { addNeed(L, need, at, what); return true; }
  L.error(code, at, `${message}${benchNote(L)}`, `${tip.replace(/\.$/, "")}, ${CPU_TIP}.`);
  return false;
}

/**
 * Adds a callee's needs to the caller's, each through `name`, and refuses the call in a Bench slot (L019).
 * @param {Lowerer} L @param {AST.Node} node @param {string} name @param {NeedSite[] | undefined} needs
 */
export function calleeNeeds(L, node, name, needs) {
  if (!needs?.length) return;
  if (benchSlot(L)) {
    L.error("L019", node, `This ${L.slot.kind} lambda calls ${chainText(L.sigs, name)}.${benchNote(L)}`, `Do this work in a slot the Dialect declares tier: "cpu", or rewrite ${name} without what makes it CPU-only.`);
    return;
  }
  for (const n of needs) addNeed(L, n.need, node, `calls ${name}`, name);
}

/**
 * `a`, which calls `b`, …: the chain from a helper down to the first need of the one that has it itself.
 * @param {Signatures} sigs @param {string} name
 */
function chainText(sigs, name) {
  const names = [name];
  let need = sigs.methods[`${HELPER_OWNER}.${name}`]?.needs?.[0];
  while (need?.via && !names.includes(need.via)) {
    names.push(need.via);
    need = sigs.methods[`${HELPER_OWNER}.${need.via}`]?.needs?.[0];
  }
  const last = names[names.length - 1];
  const steps = names.slice(1).map((n, i) => `\`${names[i]}\` calls \`${n}\``).join(", ");
  const said = names.length === 1 ? `\`${last}\`, which is CPU-only` : `\`${names[0]}\`; ${steps}, which is CPU-only`;
  return `${said}: \`${last}\` ${need?.what ?? "needs the CPU tier"} (line ${need?.line ?? 1})`;
}

/** The needs a parameter's type makes: a growable list is heap. @param {Lowerer} L @param {AST.Node} node @param {string} name @param {Type} t */
export function paramNeeds(L, node, name, t) {
  if (holdsGrowable(t)) addNeed(L, "heap", node, `takes a growable list as '${name}'`);
}

/**
 * Runs `fn`, a Bench lowering of a construct; when it refuses it with any of `codes` and `L` lowers the CPU tier, every
 * trace of it is undone and false returned, so the caller can lower the construct the CPU tier's way instead.
 * @param {Lowerer} L @param {string[]} codes @param {() => void} fn
 * @returns {boolean}  whether `fn`'s lowering stands
 */
export function attempt(L, codes, fn) {
  if (!L.cpu) { fn(); return true; }
  const at = mark(L);
  fn();
  if (!L.diagnostics.slice(at.diagnostics).some((d) => codes.includes(d.code))) return true;
  undo(L, at);
  return false;
}

/** Where lowering stands, for `undo`. @param {Lowerer} L */
export const mark = (L) => ({ diagnostics: L.diagnostics.length, locals: L.locals.length, out: L.out.length, calls: L.calls.length, emits: L.emits.length, needs: L.needs.length, temps: L.temps, returns: L.returns.length, bareReturns: L.bareReturns.length, presumed: new Set(L.presumed) });

/**
 * Undoes every trace of what was lowered since `at`. (State keyed by the source's nodes, such as `keptEmpty`, is the
 * caller's to forget: a construct lowered again is lowered from the same nodes.)
 * @param {Lowerer} L @param {ReturnType<typeof mark>} at
 */
export function undo(L, at) {
  L.returns.length = at.returns;
  L.bareReturns.length = at.bareReturns;
  L.presumed = at.presumed;
  L.diagnostics.length = at.diagnostics;
  L.locals.length = at.locals;
  L.out.length = at.out;
  L.calls.length = at.calls;
  L.emits.length = at.emits;
  L.needs.length = at.needs;
  L.temps = at.temps;
}

/**
 * Whether the lambda changes the list it binds to `name` (a push, pop or item store on it, or handing it whole to a
 * helper parameter that helper changes: `sigs.methods[…].changes`, learned in an earlier pass) or, for a `let`,
 * assigns the name again: then a list literal or copy bound to it is growable and mutable. Shadowing is not told
 * apart, which only ever makes a list growable that need not be.
 * @param {Lowerer} L @param {string} name @param {boolean} rebinds  a `let`, which a later `name = …` changes
 */
export function changedLater(L, name, rebinds) {
  /** @param {unknown} n @returns {boolean} */
  const scan = (n) => {
    if (Array.isArray(n)) return n.some(scan);
    if (!n || typeof n !== "object") return false;
    const x = /** @type {any} */ (n);
    const named = (/** @type {any} */ e) => e?.type === "Identifier" && e.name === name;
    if (x.type === "CallExpression" && x.callee.type === "MemberExpression" && !x.callee.computed && named(x.callee.object) && ["push", "pop"].includes(x.callee.property.name)) return true;
    if ((x.type === "AssignmentExpression" || x.type === "UpdateExpression") && (x.left ?? x.argument)?.type === "MemberExpression" && (x.left ?? x.argument).computed && named((x.left ?? x.argument).object)) return true;
    if (rebinds && x.type === "AssignmentExpression" && named(x.left)) return true;
    if (x.type === "CallExpression" && x.callee.type === "Identifier") {
      const changes = L.sigs.methods[`${HELPER_OWNER}.${x.callee.name}`]?.changes;
      if (changes && x.arguments.some((/** @type {any} */ a, /** @type {number} */ i) => changes[i] && named(a))) return true;
    }
    return Object.entries(x).some(([k, v]) => k !== "loc" && k !== "range" && scan(v));
  };
  return scan(L.ast.body);
}

/**
 * Makes a list literal or copy growable and mutable (the CPU tier), recording `heap` at it.
 * @param {Lowerer} L @param {Expr} v @param {AST.Node} node
 */
export function makeGrowable(L, v, node) {
  if (!(typeof v.t === "object" && "list" in v.t) || v.t.mut) return;
  if (v.k !== "array" && v.k !== "concat") return;
  // A list the lambda grows takes any string, as a let does (stmt.js): numbers have no literal types, strings do.
  const item = v.t.list;
  v.t = growable(typeof item === "object" && "enum" in item ? "str" : widenLiterals(item));
  addNeed(L, "heap", node, "changes a list it makes");
}

/**
 * The list local a push, pop or item store changes, after its checks: L012 in Bench, L020 on a read-only list, and the
 * receiver spilled to a temporary when it is not a plain local (or a local narrowed from an optional) (a list is a reference, so the temporary is the list).
 * @param {Lowerer} L @param {AST.Expression} recvNode @param {Expr} recv @param {AST.Node} node @param {string} verb  push, pop, an item store
 * @returns {{ name: string, t: Type & { list: Type } } | null}
 */
export function listToChange(L, recvNode, recv, node, verb) {
  if (!(typeof recv.t === "object" && "list" in recv.t)) return null;
  if (!cpuOnly(L, "heap", node, "changes a list", "L012", `${verb === "an item store" ? "Storing into a list element" : `${verb} on a list`} changes it at run time.`, verb === "an item store" ? "Change a field of the item instead, after checking it exists: const m = list[i]; if (m) m.x = 1" : "Build the list you need with a literal or a query")) return null;
  if (!recv.t.mut) {
    const text = L.src.slice(recvNode.range[0], recvNode.range[1]);
    // A helper's parameter is read-only because some call passes it a list that is not mutable there: a list its caller did
    // not make by a literal or a copy, or made and then handed on under another name (an alias is not followed).
    const handed = L.slot.kind === "helper" && recv.k === "local" && L.locals.find((l) => l.name === recv.name)?.kind === "param";
    L.error("L020", node, `${text} is a read-only list (${showType(recv.t)}): ${verb} would change a list this lambda was handed, or one it never changes elsewhere.`,
      handed ? `Every call must hand ${text} a list its caller made (a literal or a copy) and passes by that list's own name, not through an alias (const b = xs; f(b)), a field or a result; or copy it first here: const mine = [...${text}]; then change mine.` : `copy it first: const mine = [...${text}]; then change mine.`);
    return null;
  }
  // A local narrowed from an optional (`const q = xs[0]; if (q != null) q.push(1)`) is read with the list's type, but its
  // declaration is the optional, which the IR's push cannot name: spill it, so the temporary is the same list.
  const declared = recv.k === "local" ? L.locals.find((l) => l.name === recv.name) : null;
  if (recv.k === "local" && !(declared && typeof declared.t === "object" && "opt" in declared.t)) return { name: recv.name, t: /** @type {any} */ (recv.t) };
  const name = L.temp(recv.t);
  L.emit({ k: "let", name, t: recv.t, value: recv, span: recv.span });
  return { name, t: /** @type {any} */ (recv.t) };
}

/**
 * An empty list bound to a name: its item type is unknown until the first push in source order (`firstPush`), and a
 * read of the name before that is L003 (`pendingRead`).
 * @param {Lowerer} L @param {string} source @param {Stmt} letStmt @param {Expr} list
 */
export function pendingList(L, source, letStmt, list) {
  const b = /** @type {any} */ (L.lookup(source));
  if (b) b.pendingList = { letStmt, list };
}

/**
 * The first push onto a pending empty list: its type, everywhere it is written, becomes a growable list of `item`.
 * @param {Lowerer} L @param {any} b  the binding @param {Type} item
 */
export function firstPush(L, b, item) {
  const t = growable(item);
  const { letStmt, list } = b.pendingList;
  delete b.pendingList;
  b.t = t;
  letStmt.t = t;
  list.t = t;
  const local = L.locals.find((l) => l.name === b.name);
  if (local) local.t = t;
  L.pendingLists.delete(list);
  if (list.span && !holdsUnknown(item)) L.listTypes.set(list.span[0], item);
  return t;
}

/** L003 for a read of an empty list before its first push. @param {Lowerer} L @param {AST.Node} node @param {string} name */
export function pendingRead(L, node, name) {
  L.error("L003", node, `'${name}' is an empty list whose item type comes from its first push, and this read comes before any.`, `Push onto ${name} before reading it, or start it with an item: const ${name} = [<first item>].`);
}

/**
 * At the end of a lambda: an empty list nothing pushes takes its item type from the lambda's inferred returns when it
 * is returned, else it is L003.
 * @param {Lowerer} L @param {Type} returns
 */
export function settlePendingLists(L, returns) {
  for (const list of L.pendingLists) {
    if (typeof returns === "object" && "list" in returns && returns.list !== "unknown") list.t = growable(returns.list, !returns.mut);
    else L.error("L003", list.span, "This empty list has no item type: nothing pushes onto it, and nothing here says what it holds.", "Push an item onto it, or start it with one: [<first item>].");
  }
  L.pendingLists.clear();
}
