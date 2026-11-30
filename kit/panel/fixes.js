// A fix is offered only if solving with it adds no new fault: each candidate is made on a copy of the tree, which
// is solved, and its faults compared with the tree's own.

import { candidates } from "./candidates.js";
import { layout } from "./layout.js";
import { find, px } from "./problems.js";
import { childrenOf } from "./ui.js";

/** @import { Cell, PanelNode } from "./panel.js" */
/** @import { Found } from "./problems.js" */
/** @import { Candidate, Edit } from "./candidates.js" */

/**
 * A copy of a tree with the edits made. Each copy remembers the path it came from, so a fault found in it can be
 * told from a new one.
 * @param {PanelNode} node
 * @param {string} path
 * @param {Map<string, Edit[]>} edits
 * @returns {PanelNode | null}
 */
function copy(node, path, edits) {
  const here = edits.get(path) ?? [];
  if (here.some((e) => e.remove)) return null;
  /** @type {Record<string, unknown>} */
  const props = { ...node.props };
  for (const { set = {}, column } of here) {
    for (const [name, value] of Object.entries(set)) {
      if (value === undefined) delete props[name];
      else props[name] = value;
    }
    if (column) {
      const columns = [.../** @type {unknown[]} */ (props.columns ?? [])];
      columns[column[0]] = column[1];
      props.columns = columns;
    }
  }
  const length = node.type === "gridRow" ? node.cells.length : node.children.length;
  /** @type {(PanelNode | null)[]} */
  const kids = new Array(length).fill(null);
  for (const [child, at, i] of childrenOf(node, path)) kids[i] = copy(child, at, edits);
  const children = kids.filter((c) => c !== null);
  const clone = { ...node, props, children, cells: node.type === "gridRow" ? kids : [], origin: path };
  if (!here.some((e) => e.wrap)) return clone;
  return { type: "col", props: { height: "fill", scroll: true }, children: [clone], cells: [], text: "", issues: [], origin: `new ${path}` };
}

/** What names a fault across a tree and its copies. @param {Found} f */
const identity = (f) => `${f.kind} ${f.axis ?? ""} ${f.cell ? "cell " : ""}${f.column === undefined ? "" : "column "}${f.box.node.origin ?? f.box.path}`;

/** @param {Found[]} found */
function severity(found) {
  /** @type {Map<string, number>} */
  const out = new Map();
  for (const f of found) out.set(identity(f), Math.max(f.excess, out.get(identity(f)) ?? 0));
  return out;
}

/**
 * Whether the change removes the faults it is for and leaves every other no worse.
 * @param {PanelNode} node
 * @param {Cell} cell
 * @param {Map<string, number>} before
 * @param {string[]} targets
 * @param {Candidate} candidate
 */
function works(node, cell, before, targets, candidate) {
  if (!candidate.edits.length) return false;
  /** @type {Map<string, Edit[]>} */
  const edits = new Map();
  for (const e of candidate.edits) edits.set(e.path, [...(edits.get(e.path) ?? []), e]);
  const tried = copy(node, node.type, edits);
  if (!tried) return false;
  const root = layout(tried, cell);
  const after = severity(find(root, cell));
  if (targets.some((t) => after.has(t))) return false;
  for (const [id, excess] of after) {
    const was = before.get(id);
    if (was === undefined || excess > was + 0.01) return false;
  }
  const { keep } = candidate;
  if (!keep) return true;
  const walk = (/** @type {import("./layout.js").Work} */ box) => /** @type {boolean} */ (box.node.origin === keep.path ? box.h >= keep.h : box.children.some(walk));
  return walk(root);
}

/** What to say when no change can be offered. @param {Found} worst @param {number} excess */
function fallback(worst, excess) {
  const { box, kind, axis } = worst;
  const { path, node } = box;
  if (kind === "unmeasured") return `leave spare room beside ${path}, or use characters with a known width`;
  const short = kind === "empty" ? `${path} has no room` : `${path} is ${px(excess)} px short${axis === "high" ? " in height" : kind === "squeezed" || kind === "clipped" || axis === "wide" ? " in width" : ""}`;
  const label = node.type === "button" ? "shorten the label, " : "";
  return `no one change tried here fixes this without a new problem: ${short}; ${label}take something out or give it more room`;
}

/** Adds the way to say a cut is meant, which no layout minds. @param {Found} worst @param {string | undefined} text */
function orMeant(worst, text) {
  const { box } = worst;
  if (worst.kind !== "clipped" || box.node.type !== "text") return text;
  return text ? `${text}; or maxLines: 1 on ${box.path} if the cut is meant` : `set maxLines: 1 on ${box.path} if the cut is meant; no other change tried here shows it whole without a new problem`;
}

/**
 * The fix line of one fault and its repeats.
 * @param {PanelNode} node  the panel's tree
 * @param {Cell} cell
 * @param {Found[]} all  every fault of the tree
 * @param {Found[]} members  the repeats this line speaks for
 * @param {Found} worst  one of `members`
 * @returns {string}
 */
export function fixFor(node, cell, all, members, worst) {
  const before = severity(all);
  const targets = members.map(identity);
  const need = Math.max(...members.map((m) => m.need));
  const excess = Math.max(...members.map((m) => m.excess));
  const each = members.map((m) => candidates(m, need, excess));
  const first = candidates(worst, need, excess);
  for (const candidate of first) {
    if (!candidate.edits.length) continue;
    const same = each.map((list) => list.find((c) => c.id === candidate.id));
    if (same.some((c) => !c)) continue;
    const edits = [...new Map(same.flatMap((c) => /** @type {Candidate} */ (c).edits).map((e) => [JSON.stringify(e, (_, v) => (v === undefined ? "remove" : v)), e])).values()];
    if (works(node, cell, before, targets, { ...candidate, edits })) return /** @type {string} */ (orMeant(worst, candidate.text));
  }
  // A change that is only words (tab labels) is advice, not a change to try.
  const advice = first.find((c) => !c.edits.length);
  return orMeant(worst, undefined) ?? advice?.text ?? fallback(worst, excess);
}
