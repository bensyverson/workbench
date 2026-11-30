// What of a solved tree does not fit, box by box.

import { LINE, textWidth, unmeasured } from "./measure.js";
import { BAR, BUTTON, TAB, gaps, max, oneLine, pads, stripWidth, sum } from "./layout.js";

/** @import { Cell, ProblemKind } from "./panel.js" */
/** @import { Work } from "./layout.js" */

/**
 * `excess` is how many px short, and orders repeats; `need` is the size wanted. `cell` marks a root larger than the
 * cell, which is not the same fault as content larger than the root.
 * @typedef {{ kind: ProblemKind, axis?: "wide" | "high", cell?: boolean, box: Work, detail: string, excess: number, need: number }} Found
 */

/** A bar narrower than this does not read as a number. */
export const MIN_BAR = 32;

export const px = (/** @type {number} */ n) => Math.round(n * 10) / 10;

/** The size a box's content needs, to compare with what the box has. @param {Work} box */
function needs(box) {
  const { node, children: kids } = box;
  const pad = pads(node);
  const gap = node.props.gap ?? 0;
  const ws = kids.map((c) => c.w);
  const hs = kids.map((c) => c.h);
  switch (node.type) {
    case "row": return { w: sum(ws) + gaps(kids.length, gap) + 2 * pad.x, h: max(hs) + 2 * pad.y };
    case "col": return { w: max(ws) + 2 * pad.x, h: sum(hs) + gaps(kids.length, gap) + 2 * pad.y };
    case "tabs": return { w: Math.max(stripWidth(node), max(ws)), h: TAB.height + max(hs) };
    case "grid": {
      const cells = kids.flatMap((row) => row.children);
      const columns = box.columns.map((w, col) => Math.max(w, max(cells.filter((c) => c.col === col).map((c) => c.w))));
      const rows = kids.map((row) => Math.max(row.h, max(row.children.map((c) => c.h))));
      return { w: sum(columns) + gaps(columns.length, gap) + 2 * pad.x, h: sum(rows) + gaps(rows.length, gap) + 2 * pad.y };
    }
    case "text": return { w: 0, h: box.lines.length * LINE };
    case "button": return { w: 0, h: BUTTON.height };
    case "slider": case "meter": return { w: 0, h: Math.min(box.h, BAR) };
    case "gridRow": case "space": return { w: 0, h: 0 };
  }
}

/** The faults of one box. @param {Work} box @param {Found[]} out */
function visit(box, out) {
  const { node } = box;
  /** @param {ProblemKind} kind @param {string} detail @param {Partial<Found>} [more] */
  const add = (kind, detail, more) => out.push({ kind, box, detail, excess: 0, need: 0, ...more });
  if (node.type === "text" || node.type === "button") {
    const whole = oneLine(node.text);
    const padding = node.type === "button" ? 2 * BUTTON.padX : 0;
    const meant = node.type === "text" && (node.props.wrap || node.props.maxLines !== undefined);
    const need = textWidth(whole) + padding;
    if (!meant && box.w > 0 && box.lines[0] !== whole) add("clipped", `${JSON.stringify(whole)} needs ${need} px, has ${px(box.w)}`, { excess: need - box.w, need });
  }
  if (node.type !== "space" && (box.w <= 0 || box.h <= 0)) add("empty", `${px(box.w)}x${px(box.h)}`);
  else if ((node.type === "meter" || node.type === "slider") && box.w < MIN_BAR) {
    add("squeezed", `a ${node.type} ${px(box.w)} px wide cannot be read`, { excess: MIN_BAR - box.w, need: MIN_BAR });
  } else {
    const need = needs(box);
    if (need.w > box.w + 0.01) add("overflow", `content needs ${px(need.w)} px wide, has ${px(box.w)}`, { axis: "wide", excess: need.w - box.w, need: need.w });
    if (need.h > box.h + 0.01 && !node.props.scroll) add("overflow", `content needs ${px(need.h)} px high, has ${px(box.h)}`, { axis: "high", excess: need.h - box.h, need: need.h });
  }
  for (const text of [node.text, ...(node.props.labels ?? [])]) {
    const odd = unmeasured(oneLine(text));
    if (odd.length) add("unmeasured", `${JSON.stringify(odd.join(""))} has no known width`);
  }
  for (const c of box.children) visit(c, out);
}

/**
 * Every fault of a solved tree, the cell's own first.
 * @param {Work} root
 * @param {Cell} cell
 * @returns {Found[]}
 */
export function find(root, cell) {
  /** @type {Found[]} */
  const out = [];
  if (root.w > cell.width) out.push({ kind: "overflow", axis: "wide", cell: true, box: root, detail: `${px(root.w)} px wide, the cell has ${cell.width}`, excess: root.w - cell.width, need: root.w });
  if (root.h > cell.height) out.push({ kind: "overflow", axis: "high", cell: true, box: root, detail: `${px(root.h)} px high, the cell has ${cell.height}`, excess: root.h - cell.height, need: root.h });
  visit(root, out);
  return out;
}
