// What does not fit, and for each the change that would fix it, naming the box to change. Trial code.

import { advance, truncate } from "../preview-spike/estimate.js";
import {
  BAR, BUTTON, LINE, METRICS, SIZE, TAB, gaps, graphemes, heightOf, max, oneLine, pads, stripWidth, sum,
  textLines, textWidth, weight, widthOf,
} from "./layout.js";

/** @typedef {import("./layout.js").Box} Box */
/**
 * `excess` orders repeats of one problem, so the worst of them speaks for all.
 * @typedef {{
 *   kind: "overflow" | "clipped" | "empty" | "squeezed" | "unmeasured", axis?: "wide" | "high",
 *   path: string, detail: string, fix: string, box: Box, excess: number,
 * }} Problem
 */

const UNSUPPORTED = /[\p{Script=Hebrew}\p{Script=Arabic}\p{Script=Devanagari}\p{Script=Bengali}\p{Script=Gurmukhi}\p{Script=Gujarati}\p{Script=Tamil}\p{Script=Telugu}\p{Script=Kannada}\p{Script=Malayalam}\p{Script=Thai}]/u;

/** A bar narrower than this does not read as a number. */
const MIN_BAR = 32;

const px = (/** @type {number} */ n) => Math.round(n * 10) / 10;
const up = (/** @type {number} */ n) => Math.ceil(n - 1e-6);

/** @param {Box} box @returns {Box[]} the boxes around it, the outer one first */
const above = (box) => (box.parent ? [...above(box.parent), box.parent] : []);

/** The boxes around one that need telling to take their height from outside. @param {Box} box */
const fitHigh = (box) => above(box).filter((b) => !b.defH && !weight(heightOf(b.node)) && !["grid", "gridRow"].includes(b.type));

const named = (/** @type {Box[]} */ boxes) => boxes.map((b) => b.path).join(", ");

/** The change that lets `box` take what is left of the cell, and scroll. @param {Box} box */
function scrolling(box) {
  const size = heightOf(box.node);
  const height = typeof size === "number" ? `height: "fill" in place of ${size}` : size === "fit" ? 'height: "fill"' : null;
  const own = [box.node.props.scroll ? null : "scroll: true", height].filter(Boolean);
  const outer = fitHigh(box);
  const steps = own.length ? [`give ${box.path} ${own.join(" and ")}`] : [];
  if (outer.length) steps.push(`${steps.length ? "also " : ""}give ${named(outer)} height: "fill"`);
  return steps.join("; ");
}

/** The fix for content `excess` px taller than `box`: the box lowest down the tallest path that can scroll. @param {Box} box @param {number} excess @param {number} need */
function tall(box, excess, need) {
  /** @type {Box | undefined} */
  let target;
  /** @type {Box | undefined} */
  let grid;
  for (let at = /** @type {Box | undefined} */ (box); at; at = [...at.children].sort((a, b) => b.h - a.h)[0]) {
    if (at.type === "grid") {
      const alone = at.parent?.type === "col" && at.parent.children.length === 1;
      if (alone && at.h > excess) target = at.parent ?? target;
      else if (at.h > excess && !target?.node.props.scroll) grid = at;
      break;
    }
    const stacks = at.type === "col" && at.children.length > 1;
    if ((stacks || at.node.props.scroll) && at.h > excess) target = at;
  }
  if (grid) {
    const outer = fitHigh(grid);
    return `put ${grid.path} inside ui.col({ height: "fill", scroll: true }, <that grid>)${outer.length ? `; also give ${named(outer)} height: "fill"` : ""}`;
  }
  if (target) {
    const steps = scrolling(target);
    if (steps) return steps;
  }
  if (box.type === "text") return `raise ${box.path} height to ${up(need)}, or remove its height`;
  if (typeof box.node.props.height === "number") return `raise ${box.path} height from ${box.node.props.height} to ${up(need)}, or remove its height`;
  return `make ${box.path} need less height: fewer children, or less pad and gap`;
}

/** The fix for content `excess` px wider than `box`. @param {Box} box @param {number} excess */
function wide(box, excess) {
  const { node, path, children } = box;
  if (node.type === "grid") {
    const sizes = node.props.columns ?? [];
    const widest = (/** @type {(size: unknown) => boolean} */ ok) =>
      box.columns.map((w, i) => ({ w, i })).filter((c) => ok(sizes[c.i]) && c.w > excess).sort((a, b) => b.w - a.w)[0];
    const fixed = widest((s) => typeof s === "number");
    if (fixed) return `lower columns[${fixed.i}] of ${path} from ${px(fixed.w)} to ${Math.floor(fixed.w - excess)}`;
    const fit = widest((s) => s === "fit");
    if (fit) return `make columns[${fit.i}] of ${path} "fill" in place of "fit", and give its texts maxLines: 1 if a cut is meant`;
    return `give ${path} fewer or narrower columns, or less pad and gap`;
  }
  if (node.type === "tabs" && stripWidth(node) > box.w) return `shorten the labels of ${path}, or use fewer tabs`;
  const fixed = children.filter((c) => typeof c.node.props.width === "number" && c.w > excess).sort((a, b) => b.w - a.w)[0];
  if (node.type === "row") {
    const text = children.filter((c) => c.type === "text" && widthOf(c.node) === "fit" && c.w > excess).sort((a, b) => b.w - a.w)[0];
    if (text) return `give ${text.path} width: "fill" so it takes only what is left, with wrap: true, or maxLines: 1 if a cut is meant`;
    if (fixed) return `lower ${fixed.path} width from ${fixed.node.props.width} to ${Math.floor(fixed.w - excess)}`;
    return `the children of ${path} are too wide side by side: shorten them, use fewer, or stack some in a ui.col`;
  }
  if (fixed) return `lower ${fixed.path} width from ${fixed.node.props.width} to ${Math.floor(fixed.w - excess)}`;
  return `raise ${path} width, or make its content narrower`;
}

/** The fix for a line cut short that needs `need` px. @param {Box} box @param {number} need */
function cut(box, need) {
  const { parent, path } = box;
  let room;
  if (typeof box.node.props.width === "number") {
    room = `raise ${path} width to ${up(need)}`;
  } else if (parent?.type === "gridRow") {
    const grid = /** @type {Box} */ (parent.parent);
    const size = grid.node.props.columns?.[box.col];
    room = typeof size === "number"
      ? `widen columns[${box.col}] of ${grid.path} to ${up(need)}`
      : `give columns[${box.col}] of ${grid.path} ${up(need)} px by narrowing the other columns`;
  } else {
    const limit = above(box).reverse().find((b) => typeof b.node.props.width === "number");
    if (limit) room = `widen ${limit.path} (width ${limit.node.props.width})`;
    else if (parent?.type === "row" && parent.children.length > 1) room = `narrow the other children of ${parent.path}`;
    else room = `give ${path} less pad around it`;
  }
  return box.type === "button" ? `${room}, or shorten the label` : `${room}; or set wrap: true on ${path}, or maxLines: 1 if the cut is meant`;
}

/** The fix for a box with no width or no height. @param {Box} box */
function empty(box) {
  const { node, path, parent } = box;
  if (node.type === "text" && !node.text) return `leave ${path} out when its string is empty: <condition> ? <node> : null`;
  const dim = box.w <= 0 ? "width" : "height";
  const size = dim === "width" ? widthOf(node) : heightOf(node);
  const definite = (/** @type {Box} */ b) => (dim === "width" ? b.defW : b.defH);
  if (weight(size) && parent && !definite(parent)) {
    const outer = above(box).filter((b) => !definite(b));
    return `${dim} "fill" has nothing to share here: give ${named(outer)} ${dim}: "fill", or give ${path} a ${dim} in pixels`;
  }
  if (parent?.type === "gridRow" && dim === "width") return `give ${path}'s column of ${parent.parent?.path} a width in pixels`;
  if (weight(size) && parent) return `the other children of ${parent.path} leave ${path} no room: make them smaller`;
  return `${path} has nothing to take its ${dim} from: leave it out (<condition> ? <node> : null) or give it a ${dim} in pixels`;
}

/** What a box's content needs, to compare with what it has. @param {Box} box */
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
    case "text": return { w: 0, h: (box.lines?.length ?? 0) * LINE };
    case "button": return { w: 0, h: BUTTON.height };
    case "slider": case "meter": return { w: 0, h: Math.min(box.h, BAR) };
    case "gridRow": case "space": return { w: 0, h: 0 };
  }
}

/** @param {string} text */
const unmeasured = (text) => [...new Set(graphemes(oneLine(text)).filter((g) => UNSUPPORTED.test(g) || advance(g, METRICS).guessed))];

/**
 * @param {Box} box
 * @param {(kind: Problem["kind"], box: Box, detail: string, fix: string, excess?: number, axis?: Problem["axis"]) => void} add
 */
function visit(box, add) {
  const { node, path } = box;
  if (node.type === "text") {
    box.lines = textLines(box);
    const whole = oneLine(node.text);
    const meant = node.props.wrap || node.props.maxLines !== undefined;
    if (!meant && box.w > 0 && box.lines[0] !== whole) add("clipped", box, `${JSON.stringify(whole)} needs ${textWidth(whole)} px, has ${px(box.w)}`, cut(box, textWidth(whole)), textWidth(whole) - box.w);
  } else if (node.type === "button") {
    const whole = oneLine(node.text);
    const shown = truncate(whole, METRICS, SIZE, Math.max(0, box.w - 2 * BUTTON.padX));
    box.lines = [shown.text];
    const need = textWidth(whole) + 2 * BUTTON.padX;
    if (shown.clipped && box.w > 0) add("clipped", box, `${JSON.stringify(whole)} needs ${need} px, has ${px(box.w)}`, cut(box, need), need - box.w);
  }
  if (node.type !== "space" && (box.w <= 0 || box.h <= 0)) add("empty", box, `${px(box.w)}x${px(box.h)}`, empty(box));
  else if ((node.type === "meter" || node.type === "slider") && box.w < MIN_BAR) {
    add("squeezed", box, `a ${node.type} ${px(box.w)} px wide cannot be read`, `give ${path} at least ${MIN_BAR} px: set its width in pixels, or take room from the other children of ${box.parent?.path}`, MIN_BAR - box.w);
  } else {
    const need = needs(box);
    if (need.w > box.w + 0.01) add("overflow", box, `content needs ${px(need.w)} px wide, has ${px(box.w)}`, wide(box, need.w - box.w), need.w - box.w, "wide");
    if (need.h > box.h + 0.01 && !node.props.scroll) add("overflow", box, `content needs ${px(need.h)} px high, has ${px(box.h)}`, tall(box, need.h - box.h, need.h), need.h - box.h, "high");
  }
  for (const text of [node.text, ...(node.props.labels ?? [])]) {
    const odd = unmeasured(text);
    if (odd.length) add("unmeasured", box, `${JSON.stringify(odd.join(""))} has no known width`, `leave spare room beside ${path}, or use characters with a known width`);
  }
  for (const c of box.children) visit(c, add);
}

/**
 * Every problem of a solved tree, the cell's own first.
 * @param {Box} root
 * @param {{ width: number, height: number }} cell
 * @returns {Problem[]}
 */
export function inspect(root, cell) {
  /** @type {Problem[]} */
  const problems = [];
  /** @type {Parameters<typeof visit>[1]} */
  const add = (kind, box, detail, fix, excess = 0, axis) => {
    problems.push({ kind, axis, path: box.path, detail, fix, box, excess });
  };
  if (root.w > cell.width) add("overflow", root, `${px(root.w)} px wide, the cell has ${cell.width}`, `lower ${root.path} width to ${cell.width} or less, or remove it`, root.w - cell.width, "wide");
  if (root.h > cell.height) add("overflow", root, `${px(root.h)} px high, the cell has ${cell.height}`, tall(root, root.h - cell.height, root.h), root.h - cell.height, "high");
  visit(root, add);
  return problems;
}
