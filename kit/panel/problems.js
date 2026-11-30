// What of a solved tree does not fit, box by box.

import { LINE, exactWidth, textWidth, unmeasured } from "./measure.js";
import { BUTTON, TAB, gaps, gutter, max, oneLine, pads, stripWidth, sum } from "./layout.js";

/** @import { Cell, ProblemKind } from "./panel.js" */
/** @import { Work } from "./layout.js" */

/**
 * `excess` is how many px short, and orders repeats; `need` is the size wanted. `cell` marks a root larger than the
 * cell, which is not the same fault as content larger than the root. `column` is the width of the grid column a box
 * is wider than.
 * @typedef {{ kind: ProblemKind, axis?: "wide" | "high", cell?: boolean, column?: number, box: Work, detail: string, excess: number, need: number }} Found
 */

/** A bar narrower than this does not read as a number. */
export const MIN_BAR = 32;
/**
 * The least height of each bar. A meter is a frame 2 px inside its box with the fill 1 px inside that, so under 7 px no
 * fill shows. A slider is pressed and dragged over its whole box and shows a knob 3 px lower than it on a 3 px track:
 * 11 px, the type's size, leaves a knob that stands out and a strip a pointer can hit.
 */
export const BAR_HIGH = Object.freeze({ meter: 7, slider: 11 });

export const px = (/** @type {number} */ n) => Math.round(n * 10) / 10;

/** The size a box's content needs, to compare with what the box has. @param {Work} box */
function needs(box) {
  const { node, children: kids } = box;
  const pad = pads(node);
  const gap = node.props.gap ?? 0;
  const ws = kids.map((c) => c.w);
  const hs = kids.map((c) => c.h);
  switch (node.type) {
    case "row": return { w: sum(ws) + gaps(kids.length, gap) + 2 * pad.x + gutter(node), h: max(hs) + 2 * pad.y };
    case "col": return { w: max(ws) + 2 * pad.x + gutter(node), h: sum(hs) + gaps(kids.length, gap) + 2 * pad.y };
    case "tabs": return { w: Math.max(stripWidth(node), max(ws)), h: TAB.height + max(hs) };
    case "grid": {
      // A cell wider than its column is the cell's own fault.
      const rows = kids.map((row) => Math.max(row.h, max(row.children.map((c) => c.h))));
      return { w: sum(box.columns) + gaps(box.columns.length, gap) + 2 * pad.x, h: sum(rows) + gaps(rows.length, gap) + 2 * pad.y };
    }
    // A line is wider than its box only where the box is narrower than a character or an ellipsis.
    case "text": return { w: max(box.lines.map(exactWidth)), h: box.lines.length * LINE };
    case "button": return { w: max(box.lines.map((line) => (line ? exactWidth(line) + 2 * BUTTON.padX : 0))), h: BUTTON.height };
    // A bar holds nothing: its least size is judged by itself.
    case "slider": case "meter": case "gridRow": case "space": return { w: 0, h: 0 };
  }
}

/** The height of the header rows that stay at the top of a box that scrolls: the highest of its grids'. @param {Work} box @returns {number} */
function stuck(box) {
  return max(box.children.map((c) => {
    if (c.node.props.scroll) return 0;
    if (c.node.type !== "grid") return stuck(c);
    return sum(c.children.filter((row) => row.node.props.header).map((row) => row.h));
  }));
}

/** The faults of one box. @param {Work} box @param {Found[]} out */
function visit(box, out) {
  const { node } = box;
  /** @param {ProblemKind} kind @param {string} detail @param {Partial<Found>} [more] */
  const add = (kind, detail, more) => out.push({ kind, box, detail, excess: 0, need: 0, ...more });
  let cut = false;
  const column = box.parent?.node.type === "gridRow" ? box.parent.parent?.columns[box.col] : undefined;
  if (column !== undefined && box.w > column + 0.01) {
    add("overflow", `${px(box.w)} px wide, its column has ${px(column)}`, { axis: "wide", column, excess: box.w - column, need: box.w });
  }
  if (node.type === "text" || node.type === "button") {
    const whole = oneLine(node.text);
    const padding = node.type === "button" ? 2 * BUTTON.padX : 0;
    const meant = node.type === "text" && (node.props.wrap || node.props.maxLines !== undefined);
    const need = textWidth(whole) + padding;
    cut = !meant && box.w > 0 && box.lines[0] !== whole;
    if (cut) add("clipped", `${JSON.stringify(whole)} needs ${need} px, has ${px(box.w)}`, { excess: need - box.w, need });
  }
  // A space is only room, and none is no fault, unless a press is meant to land on it.
  if ((node.type !== "space" || node.props.send) && (box.w <= 0 || box.h <= 0)) add("empty", `${px(box.w)}x${px(box.h)}`);
  else if (node.type === "meter" || node.type === "slider") {
    const high = BAR_HIGH[node.type];
    if (box.w < MIN_BAR) add("squeezed", `a ${node.type} ${px(box.w)} px wide cannot be read`, { excess: MIN_BAR - box.w, need: MIN_BAR });
    if (box.h < high) add("squeezed", `a ${node.type} ${px(box.h)} px high cannot be ${node.type === "slider" ? "pressed" : "read"}`, { axis: "high", excess: high - box.h, need: high });
  } else {
    const need = needs(box);
    if (need.w > box.w + 0.01 && !cut) add("overflow", `content needs ${px(need.w)} px wide, has ${px(box.w)}`, { axis: "wide", excess: need.w - box.w, need: need.w });
    if (need.h > box.h + 0.01) {
      if (!node.props.scroll) add("overflow", `content needs ${px(need.h)} px high, has ${px(box.h)}`, { axis: "high", excess: need.h - box.h, need: need.h });
      else {
        // Scrolling reaches everything only if a line of it shows.
        const header = stuck(box);
        const view = box.h - header;
        if (view < LINE) add("squeezed", `a box that scrolls shows ${px(Math.max(0, view))} px${header ? " under its header" : ""}, less than a line`, { axis: "high", excess: LINE - view, need: header + LINE });
      }
    }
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
