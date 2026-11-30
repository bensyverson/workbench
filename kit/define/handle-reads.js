// A handle is not a value (handles.js). This says so, as S301: for the reads a Program's handles recorded as its code
// ran, and for a handle a file's text tests or compares, which no running code can notice (an object is always truthy
// and never equal to undefined or null, so `if (<part>.out.<port>)` silently takes one side). The number is among the
// workbench's S codes, and kit/define says it, since any Program file that holds handles may meet it.

import { valueReadsOf } from "./handles.js";
import { parseModule, walkNodes } from "../parse/module.js";

/** @import * as T from "./define.js" */
/** @import { Loc } from "../parse/ast.js" */

const TIP = "pass the handle where a handle goes; values flow only when the Programs run, so build-time code cannot compute with one or branch on one";

// the scan judges a chain's shape, so it also meets plain data shaped like one
const SCAN_TIP = `${TIP}. If this is no handle but a field of your own named in, out, frame, param or view, rename it`;

/** @param {string} handle @param {string} how @param {{ file: string, loc: Loc }} at @param {string} [tip] @returns {T.BuildDiagnostic} */
const s301 = (handle, how, at, tip = TIP) => ({ code: "S301", severity: "error", message: `${handle} is ${how} at build time; a handle is not a value: it only names a port, a frame, a param or a view`, tip, loc: at.loc, range: [0, 0], file: at.file });

/** S301 for each place a Program's handles were read as a number or a string. @param {object} program @returns {T.BuildDiagnostic[]} */
export const readDiagnostics = (program) => valueReadsOf(program).map((r) => s301(r.handle, "read as a value", r));

const SIDES = ["out", "in", "frame", "param", "view"];
/** Binary operators that compare, or ask about membership of, a value: a handle there is never what the author meant. */
const COMPARISONS = ["===", "!==", "==", "!=", "in", "instanceof"];
const LOGICAL = ["&&", "||", "??"];

/** A member's property name, when the text says it. @param {any} m @returns {string | null} */
const propertyOf = (m) => (m?.type !== "MemberExpression" ? null : !m.computed && m.property.type === "Identifier" ? m.property.name : m.computed && m.property.type === "Literal" && typeof m.property.value === "string" ? m.property.value : null);

/** A member chain as text, `a.out.x`. @param {any} m @returns {string | null} */
function chainText(m) {
  if (m?.type === "Identifier") return m.name;
  if (m?.type === "ThisExpression") return "this";
  const p = propertyOf(m);
  const o = p === null ? null : chainText(m.object);
  return o === null ? null : `${o}.${p}`;
}

/**
 * The names a handle's chain may go on past `<part>.out` or `<part>.in`: a port, and for a family member the held
 * part, its input and that input's member.
 */
const MOST_PORT_NAMES = 4;

/** A chain ending `.<side>.<name>`, or a longer one through `.out` or `.in` (a family member): its text and node, or null. @param {any} n @returns {{ text: string, node: any } | null} */
export function handleChain(n) {
  const node = n?.type === "ChainExpression" ? n.expression : n;
  let at = node;
  for (let names = 1; names <= MOST_PORT_NAMES && propertyOf(at) !== null; names++, at = at.object) {
    const side = propertyOf(at.object);
    if (side === null || !SIDES.includes(side) || (names > 1 && side !== "out" && side !== "in")) continue;
    const text = chainText(node);
    return text === null ? null : { text, node };
  }
  return null;
}

/**
 * S301 for each handle a Program file's text tests or compares, in the order of its lines. It judges the text's shape
 * (a chain ending `.out.<x>`, `.in.<x>`, `.frame.<x>`, `.param.<x>` or `.view.<x>`, or going on
 * past `.out.<x>` or `.in.<x>` as a family member's does), so it is for a file whose host
 * knows it holds handles: on any other file such a chain may be plain data. Text that does not parse throws.
 * @param {string} text  the file's source @param {string} file  how a diagnostic names it
 * @returns {T.BuildDiagnostic[]}
 */
export function scanHandleTests(text, file) {
  /** @type {T.BuildDiagnostic[]} */
  const out = [];
  /** @type {Set<any>} */
  const seen = new Set();
  /** A handle chain here is reported, once; whether `e` is one. @param {any} e */
  const hit = (e) => {
    const c = handleChain(e);
    if (c === null) return false;
    if (!seen.has(c.node)) { seen.add(c.node); out.push(s301(c.text, "tested or compared", { file, loc: c.node.loc }, SCAN_TIP)); }
    return true;
  };
  /**
   * An expression that may be in a test position: a handle there is tested, and so is a logical's left operand and,
   * when the logical itself is tested, its right (otherwise the right is the logical's result, which may be a handle).
   * @param {any} e @param {boolean} inTest
   */
  const check = (e, inTest) => {
    if (e?.type === "LogicalExpression" && LOGICAL.includes(e.operator)) { check(e.left, true); check(e.right, inTest); }
    else if (e?.type === "SequenceExpression") check(e.expressions[e.expressions.length - 1], inTest);
    else if (e?.type === "ConditionalExpression" && inTest) { check(e.consequent, true); check(e.alternate, true); }
    else if (inTest) hit(e);
  };
  /** An operand of a comparison: whatever it may evaluate to is compared. @param {any} e @returns {boolean} */
  const compared = (e) => {
    if (e?.type === "LogicalExpression" && LOGICAL.includes(e.operator)) return compared(e.left) || compared(e.right);
    if (e?.type === "SequenceExpression") return compared(e.expressions[e.expressions.length - 1]);
    if (e?.type === "ConditionalExpression") return compared(e.consequent) || compared(e.alternate);
    return hit(e);
  };
  walkNodes(parseModule(text), (n) => {
    const node = /** @type {any} */ (n);
    switch (node.type) {
      case "IfStatement": case "ConditionalExpression": case "WhileStatement": case "DoWhileStatement": case "ForStatement":
        if (node.test) check(node.test, true);
        break;
      case "UnaryExpression":
        if (node.operator === "!" || node.operator === "typeof") check(node.argument, true);
        break;
      case "LogicalExpression":
        check(node, false);
        break;
      case "BinaryExpression":
        if (COMPARISONS.includes(node.operator)) { void (compared(node.left) || compared(node.right)); }
        break;
      case "SwitchStatement":
        check(node.discriminant, true);
        for (const c of node.cases) if (c.test) compared(c.test);
        break;
    }
  });
  return out.sort((a, b) => a.loc.start.line - b.loc.start.line);
}
