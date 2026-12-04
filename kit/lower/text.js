// Text in the CPU tier (string stage A, project/2026-12-01-strings-design-draft.md, section 3.1): `s.utf16Codes()` and
// `fromUtf16Codes(xs, a, b)`. Both record the `text` need; in a Bench slot each is L012 naming the tier. A string's
// characters are read as a list of code units and built back from one, so the language stays small: every other read
// is list code the tier already has.

import { presentTip } from "./nullcheck.js";
import { growable, assignable } from "../ir/types.js";
import { expr, check, seq, bad, spanOf, describe } from "./expr.js";
import { settle } from "./numeric.js";
import { cpuOnly } from "./needs.js";
import { FROM_CODES, UTF16_CODES } from "./codes.js";

/** @import * as AST from "../parse/ast.js" */
/** @import { Expr, Type } from "../ir/ir.js" */
/** @import { Lowerer } from "./lowerer.js" */

/** Whether a receiver of type `t` may have `utf16Codes`: a string, an enum (a string by value), or either possibly empty. @param {Type} t */
export function isTextReceiver(t) {
  const base = typeof t === "object" && "opt" in t ? t.opt : t;
  return base !== "unknown" && assignable(base, "str");
}

/**
 * `<s>.utf16Codes()`: the string's UTF-16 code units as a read-only growable list of the Dialect's number type (one cell
 * per unit made; a character above U+FFFF is two).
 * @param {Lowerer} L @param {AST.CallExpression} node @param {Expr} recv  the receiver, already lowered
 * @returns {Expr}
 */
export function codesCall(L, node, recv) {
  const callee = /** @type {AST.MemberExpression} */ (node.callee);
  if (!cpuOnly(L, "text", node, "reads text", "L012", `${L.src.slice(callee.range[0], callee.range[1])}() reads a string's characters, which only the CPU tier does.`, "Take the codes as a parameter or compute them in the host")) return bad(node);
  if (node.arguments.length) { L.error("L015", node, `${UTF16_CODES} takes no arguments.`, `Write s.${UTF16_CODES}().`); return bad(node); }
  let of = recv;
  if (typeof recv.t === "object" && "opt" in recv.t) {
    const what = L.src.slice(callee.object.range[0], callee.object.range[1]);
    L.error("L008", callee.object, `'${what}' may be empty here.`, presentTip(L, callee.object));
    of = { ...recv, t: recv.t.opt };
  }
  return L.ex({ k: "op", op: "codes", args: [of], t: growable(L.environment.numberType ?? "f64", true), span: spanOf(node) });
}

/**
 * `fromUtf16Codes(xs, a, b)`: the string of `xs[a..b)`, each item taken as `String.fromCharCode` takes it; `b` is
 * optional (the end). A range outside `0 <= a <= b <= xs.length` traps `index`; one cell per unit made.
 * @param {Lowerer} L @param {AST.CallExpression} node
 * @returns {Expr}
 */
export function fromCodesCall(L, node) {
  const args = /** @type {AST.Expression[]} */ (node.arguments);
  if (!cpuOnly(L, "text", node, "builds text", "L012", `${FROM_CODES}() builds a string from code units, which only the CPU tier does.`, "Build the string in the host")) return bad(node);
  if (args.length !== 2 && args.length !== 3) {
    L.error("L015", node, `${FROM_CODES} got ${args.length} argument${args.length === 1 ? "" : "s"}.`, `${FROM_CODES} takes 2 or 3: the list of codes, a start and an optional end, as in ${FROM_CODES}(codes, 0, codes.length).`);
    return bad(node);
  }
  const n = L.environment.numberType ?? "f64";
  const [xs, ...bounds] = seq(L, [
    () => {
      const e = settle(L, expr(L, args[0]));
      const t = e.t;
      if (t !== "unknown" && !(typeof t === "object" && "list" in t && t.list === n)) {
        L.error("L003", args[0], `This is ${describe(t)}, but argument 1 of ${FROM_CODES} needs a list of ${n} numbers.`, `Pass the codes: ${FROM_CODES}(s.${UTF16_CODES}(), a, b), or a list of ${n}.`);
        return bad(args[0]);
      }
      return e;
    },
    ...args.slice(1).map((a, i) => () => check(L, a, n, `argument ${i + 2} of ${FROM_CODES}`)),
  ]);
  if (xs.t === "unknown") return bad(node);
  return L.ex({ k: "op", op: "fromcodes", args: [xs, ...bounds], t: "str", span: spanOf(node) });
}
