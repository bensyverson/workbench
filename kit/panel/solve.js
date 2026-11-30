// A panel's tree solved in a cell: `solve` gives every box its place as plain data (what a page draws); `inspect`
// also lists what does not fit, with fixes (what a preview and a check say).

import { fixFor } from "./fixes.js";
import { TAB, layout, lineAt } from "./layout.js";
import { LINE, textWidth } from "./measure.js";
import { find } from "./problems.js";
import { LOOKS, DATA, canonical, every, hidden } from "./tree.js";
import { childrenOf, isPanelNode } from "./ui.js";
import { MOST } from "./values.js";

/** @import { Box, Cell, Diagnostic, Inspected, PanelNode, Problem, Solved, TabLabel } from "./panel.js" */
/** @import { Work } from "./layout.js" */
/** @import { Found } from "./problems.js" */

/** Where a tabs box's labels go. @param {Work} box @returns {TabLabel[]} */
function strip(box) {
  let x = box.x;
  return (box.node.props.labels ?? []).map((text) => {
    const w = textWidth(text) + 2 * TAB.padX;
    const tab = { x, y: box.y, w, h: TAB.height, label: { text, x: x + TAB.padX, y: box.y + Math.floor((TAB.height - LINE) / 2), w: textWidth(text) } };
    x += w;
    return tab;
  });
}

/** The solved box as plain data. @param {Work} box @returns {Box} */
function plain(box) {
  const { node } = box;
  const { x, y, w, h, path } = box;
  /** @type {Box} */
  const out = { type: node.type, path, x, y, w, h, props: { ...node.props }, children: box.children.map(plain) };
  if (box.parent?.node.type === "gridRow") out.col = box.col;
  if (node.type === "text" || node.type === "button") {
    out.text = node.text;
    out.lines = box.lines.map((line, i) => {
      const at = lineAt(box, line);
      return { ...at, y: at.y + i * LINE };
    });
  }
  if (node.type === "tabs") out.strip = strip(box);
  if (node.type === "grid") out.columns = box.columns;
  if (node.props.scroll) {
    const pad = Array.isArray(node.props.pad) ? node.props.pad[0] : node.props.pad ?? 0;
    out.content = box.children.reduce((low, c) => Math.max(low, c.y + c.h + pad), box.y) - box.y;
  }
  return out;
}

/** Every structural mistake of a tree, with its path. @param {PanelNode} node @param {string} path @returns {Diagnostic[]} */
function mistakes(node, path) {
  return [
    ...node.issues.map((i) => ({ ...i, severity: /** @type {const} */ ("error"), path })),
    ...childrenOf(node, path).flatMap(([child, at]) => mistakes(child, at)),
  ];
}

/** @param {PanelNode} node @param {Cell} cell */
function solved(node, cell) {
  if (!isPanelNode(node)) throw new TypeError("a panel is solved from the node its layout returned: ui.col, ui.row and the others");
  if (![cell.width, cell.height].every((side) => side >= 0 && side <= MOST)) {
    throw new TypeError(`a cell is { width, height }, each from 0 to ${MOST} px; got ${cell.width} x ${cell.height}`);
  }
  const work = layout(node, cell);
  const diagnostics = mistakes(node, node.type);
  if (node.type === "gridRow") {
    diagnostics.unshift({ code: "G007", message: "the panel is a gridRow, which only a grid holds", fix: "return ui.grid({ columns: [<size>, …] }, <gridRow>, …), or use ui.row", severity: "error", path: node.type });
  }
  return { work, result: { cell: { width: cell.width, height: cell.height }, root: plain(work), diagnostics } };
}

/**
 * Every box's place in a cell of this size, and the tree's structural mistakes. A wrong prop is left out.
 * @param {PanelNode} node  what `layout(snapshot, ui)` returned
 * @param {Cell} cell
 * @returns {Solved}
 */
export function solve(node, cell) {
  return solved(node, cell).result;
}

/**
 * Faults of one kind at one place in like boxes are one problem, with one fix: two boxes alike are one piece of the
 * panel's code here, though the tree prints both. The rows of a grid are alike whatever they hold, since a column is
 * one thing to change.
 * @param {Box} root
 * @param {Found[]} found
 */
function group(root, found) {
  const paths = canonical(root, [...DATA, ...LOOKS], 2);
  const boxes = new Map(every(root).map((b) => [b.path, b]));
  /** @type {Map<string, Found[]>} */
  const groups = new Map();
  for (const f of found) {
    const at = /** @type {Box} */ (boxes.get(f.box.path));
    const place = /** @type {string} */ (paths.get(at)).replace(/gridRow\[\d+\]\//g, "gridRow[*]/");
    const key = `${f.kind} ${f.axis ?? ""} ${f.cell ?? ""} ${f.column !== undefined} ${place}`;
    groups.set(key, [...(groups.get(key) ?? []), f]);
  }
  return { boxes, groups: [...groups.values()] };
}

/** A fix is found by solving the tree again for each candidate, so only the first problem lines get one. */
const FIXED = 20;
const NOT_TRIED = `not tried: only the first ${FIXED} problems get a fix; fix those, then preview again`;

/**
 * The solved panel with its problems: what does not fit, one line for each fault and its repeats, with a fix.
 * @param {PanelNode} node
 * @param {Cell} cell
 * @returns {Inspected}
 */
export function inspect(node, cell) {
  const { work, result } = solved(node, cell);
  const found = find(work, cell);
  const { boxes, groups } = group(result.root, found);
  const gone = hidden(result.root);
  const problems = groups.map((members, i) => {
    const worst = members.reduce((a, b) => (b.excess > a.excess ? b : a));
    const paths = [...new Set(members.map((m) => m.box.path))];
    /** @type {Problem} */
    const problem = {
      number: i + 1,
      kind: worst.kind,
      ...(worst.axis ? { axis: worst.axis } : {}),
      path: worst.box.path,
      paths,
      detail: worst.detail,
      // what to do about unknown widths takes no solve
      fix: i < FIXED || worst.kind === "unmeasured" ? fixFor(node, cell, found, members, worst) : NOT_TRIED,
      unseen: paths.every((p) => gone.has(/** @type {Box} */ (boxes.get(p)))),
    };
    return problem;
  });
  return { ...result, problems };
}
