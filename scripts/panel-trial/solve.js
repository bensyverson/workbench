// The solver of the layout draft: widths first, then heights and places, then problems. Trial code.
// No Node built-ins and no browser: text is measured with the preview spike's estimator.
//
// A box is "definite" on an axis when its size there does not come from its content. Fill children share what is
// left of a definite box; in a box that is as large as its content they take their content's size.

import { advance, split, truncate, width, wrap } from "../preview-spike/estimate.js";

const SIZE = 11;
const LINE = 15;
const BUTTON = { padX: 8, height: 19 };
const TAB = { padX: 6, height: 19 };

/** The ranges the spike's nominal advance stands for: Latin, Greek, Cyrillic and punctuation. */
const COVERED = [[0x20, 0x7e], [0xa0, 0x24f], [0x370, 0x3ff], [0x400, 0x52f], [0x1e00, 0x1eff], [0x2010, 0x205e], [0x20a0, 0x20c0]];
/** @type {import("../preview-spike/estimate.js").Metrics} */
const METRICS = {
  table: Object.fromEntries(COVERED.flatMap(([lo, hi]) => Array.from({ length: hi - lo + 1 }, (_, i) => [String.fromCodePoint(lo + i), 0.62]))),
  narrow: 1,
  wide: 1,
  emoji: 1.37,
};
const UNSUPPORTED = /[\p{Script=Hebrew}\p{Script=Arabic}\p{Script=Devanagari}\p{Script=Bengali}\p{Script=Gurmukhi}\p{Script=Gujarati}\p{Script=Tamil}\p{Script=Telugu}\p{Script=Kannada}\p{Script=Malayalam}\p{Script=Thai}]/u;

/** @typedef {import("./ui.js").UiNode} UiNode */
/** @typedef {import("./ui.js").Size} Size */
/** @typedef {{ kind: "overflow" | "clipped" | "empty" | "unmeasured", path: string, detail: string }} Problem */
/**
 * @typedef {{
 *   node: UiNode, type: string, path: string, x: number, y: number, w: number, h: number,
 *   defW: boolean, defH: boolean, children: Box[], lines?: string[],
 *   row: number, col: number, columns: number[], rowHeights: number[],
 * }} Box
 */

const sum = (/** @type {number[]} */ list) => list.reduce((a, b) => a + b, 0);
const max = (/** @type {number[]} */ list) => list.reduce((a, b) => Math.max(a, b), 0);
const gaps = (/** @type {number} */ count, /** @type {number} */ gap) => Math.max(0, count - 1) * gap;
/** @param {Size} size @returns {number} the weight of a fill size, 0 for any other */
const weight = (size) => (size === "fill" ? 1 : typeof size === "object" ? size.fill : 0);
const textWidth = (/** @type {string} */ s) => Math.ceil(width(s, METRICS, SIZE) - 1e-6);
const clean = (/** @type {string} */ s) => s.replaceAll("\t", " ");
const oneLine = (/** @type {string} */ s) => clean(s).replace(/\r?\n/g, " ");

/** @param {UiNode} node */
function pads(node) {
  const pad = node.props.pad ?? 0;
  return Array.isArray(pad) ? { y: pad[0], x: pad[1] } : { x: pad, y: pad };
}

/** @param {UiNode} node @returns {Size} */
function widthOf(node) {
  return node.props.width ?? (["row", "col", "grid", "tabs"].includes(node.type) ? "fill" : "fit");
}
/** @param {UiNode} node @returns {Size} */
const heightOf = (node) => node.props.height ?? "fit";

/**
 * @param {UiNode} node
 * @param {string} path
 * @returns {Box}
 */
function tree(node, path) {
  /** @type {Box} */
  const box = { node, type: node.type, path, x: 0, y: 0, w: 0, h: 0, defW: false, defH: false, children: [], row: 0, col: 0, columns: [], rowHeights: [] };
  if (node.type === "grid") {
    node.rows.forEach((cells, row) => cells.forEach((cell, col) => {
      if (cell) box.children.push({ ...tree(cell, `${path}/${cell.type}[${row},${col}]`), row, col });
    }));
  } else {
    box.children = node.children.map((child, i) => tree(child, `${path}/${child.type}[${i}]`));
  }
  return box;
}

/** The width a box would take with all the room it wants. @param {Box} box @returns {number} */
function naturalWidth(box) {
  const { node } = box;
  const size = widthOf(node);
  if (typeof size === "number") return size;
  const { x } = pads(node);
  const gap = node.props.gap ?? 0;
  const kids = box.children.map(naturalWidth);
  switch (node.type) {
    case "text": return max(clean(node.text).split("\n").map((s) => textWidth(node.props.wrap ? s : oneLine(node.text))));
    case "button": return textWidth(oneLine(node.text)) + 2 * BUTTON.padX;
    case "space": return 0;
    case "row": return sum(kids) + gaps(kids.length, gap) + 2 * x;
    case "col": return max(kids) + 2 * x;
    case "tabs": return Math.max(stripWidth(node), max(kids));
    case "grid": {
      const columns = naturalColumns(box);
      return sum(columns) + gaps(columns.length, gap);
    }
  }
}

const stripWidth = (/** @type {UiNode} */ node) => sum((node.props.labels ?? []).map((l) => textWidth(l) + 2 * TAB.padX));

/** @param {Box} box a grid */
function naturalColumns(box) {
  return (box.node.props.columns ?? []).map((size, col) =>
    typeof size === "number" ? size : max(box.children.filter((c) => c.col === col).map(naturalWidth)));
}

/**
 * The sizes of things in a row along one axis.
 * @param {{ size: Size, natural: number }[]} items
 * @param {number} room  what the box has for them, gaps taken out
 * @param {boolean} definite
 * @returns {number[]}
 */
function share(items, room, definite) {
  const taken = items.map((i) => (typeof i.size === "number" ? i.size : weight(i.size) ? 0 : i.natural));
  const filling = items.map((i, at) => ({ at, weight: weight(i.size), natural: i.natural })).filter((i) => i.weight);
  if (!definite && sum(taken) + sum(filling.map((i) => i.natural)) <= room) {
    for (const i of filling) taken[i.at] = i.natural;
    return taken;
  }
  const spare = Math.max(0, Math.floor(room - sum(taken)));
  const weights = sum(filling.map((i) => i.weight));
  let left = spare;
  for (const i of filling) left -= taken[i.at] = Math.floor((spare * i.weight) / weights);
  for (const i of filling) if (left > 0) { taken[i.at]++; left--; }
  return taken;
}

/** A width across a box: fixed as asked, fill all of it, fit no wider than it. @param {Box} box @param {number} room */
function across(box, room) {
  const size = widthOf(box.node);
  box.w = typeof size === "number" ? size : weight(size) ? room : Math.min(naturalWidth(box), room);
  box.defW = size !== "fit";
}

/** Gives a box's descendants their widths; the box has its own. @param {Box} box */
function widths(box) {
  const { node } = box;
  const inner = Math.max(0, box.w - 2 * pads(node).x);
  const gap = node.props.gap ?? 0;
  if (node.type === "row") {
    const items = box.children.map((c) => {
      const size = widthOf(c.node);
      const natural = naturalWidth(c);
      return { size, natural: size === "fit" ? Math.min(natural, inner) : natural };
    });
    const got = share(items, inner - gaps(items.length, gap), box.defW);
    box.children.forEach((c, i) => {
      const size = items[i].size;
      c.w = got[i];
      c.defW = typeof size === "number" || (weight(size) > 0 && box.defW);
    });
  } else if (node.type === "grid") {
    const sizes = node.props.columns ?? [];
    const natural = naturalColumns(box);
    box.columns = share(sizes.map((size, i) => ({ size, natural: natural[i] })), box.w - gaps(sizes.length, gap), box.defW);
    for (const c of box.children) across(c, box.columns[c.col]);
  } else {
    for (const c of box.children) across(c, inner);
  }
  box.children.forEach(widths);
}

/** The lines a text shows at its width. @param {Box} box */
function textLines(box) {
  const { node } = box;
  if (!node.props.wrap) return [truncate(oneLine(node.text), METRICS, SIZE, box.w).text];
  if (box.w <= 0) return [];
  return clean(node.text).split("\n").flatMap((s) => (s ? wrap(s, METRICS, SIZE, box.w).map((l) => l.trimEnd()) : [""]));
}

/** The height a box takes from its content, at its width. @param {Box} box @returns {number} */
function naturalHeight(box) {
  const size = heightOf(box.node);
  if (typeof size === "number") return size;
  return contentHeight(box);
}

/** @param {Box} box @returns {number} */
function contentHeight(box) {
  const { node } = box;
  const { y } = pads(node);
  const gap = node.props.gap ?? 0;
  switch (node.type) {
    case "text": return textLines(box).length * LINE;
    case "button": return BUTTON.height;
    case "space": return 0;
    case "row": return max(box.children.map(naturalHeight)) + 2 * y;
    case "col": return sum(box.children.map(naturalHeight)) + gaps(box.children.length, gap) + 2 * y;
    case "tabs": return TAB.height + max(box.children.map(naturalHeight));
    case "grid": {
      const rows = rowHeights(box);
      return sum(rows) + gaps(rows.length, gap);
    }
  }
}

const rowHeights = (/** @type {Box} */ box) => box.node.rows.map((_, row) => max(box.children.filter((c) => c.row === row).map(naturalHeight)));

const offset = (/** @type {string | undefined} */ how, /** @type {number} */ spare) => (spare <= 0 ? 0 : how === "center" ? Math.floor(spare / 2) : how === "end" ? spare : 0);

/** A height across a box: fixed as asked, fill all of it, fit its content. @param {Box} box @param {number} room */
function upright(box, room) {
  const size = heightOf(box.node);
  box.h = typeof size === "number" ? size : weight(size) ? room : contentHeight(box);
  box.defH = size !== "fit";
}

/** Gives a box's descendants their heights and places; the box has its own. @param {Box} box */
function places(box) {
  const { node } = box;
  const pad = pads(node);
  const gap = node.props.gap ?? 0;
  const inner = { x: box.x + pad.x, y: box.y + pad.y, w: Math.max(0, box.w - 2 * pad.x), h: Math.max(0, box.h - 2 * pad.y) };
  const { justifyContent, alignItems } = node.props;
  const kids = box.children;
  if (node.type === "col") {
    const items = kids.map((c) => ({ size: heightOf(c.node), natural: naturalHeight(c) }));
    // A scrolling box whose content is taller than it has nothing left to share.
    const definite = box.defH && !(node.props.scroll && contentHeight(box) > box.h);
    const got = definite || !node.props.scroll ? share(items, inner.h - gaps(items.length, gap), definite) : items.map((i) => (typeof i.size === "number" ? i.size : i.natural));
    kids.forEach((c, i) => {
      c.h = got[i];
      c.defH = typeof items[i].size === "number" || (weight(items[i].size) > 0 && definite);
    });
  } else if (node.type === "row") {
    for (const c of kids) upright(c, node.props.scroll && contentHeight(box) > box.h ? contentHeight(box) - 2 * pad.y : inner.h);
  } else if (node.type === "tabs") {
    for (const c of kids) upright(c, Math.max(0, box.h - TAB.height));
  } else if (node.type === "grid") {
    box.rowHeights = rowHeights(box);
    for (const c of kids) upright(c, box.rowHeights[c.row]);
  }

  if (node.type === "row" || node.type === "col") {
    const along = node.type === "row" ? "w" : "h";
    const spare = inner[along] - sum(kids.map((c) => c[along])) - gaps(kids.length, gap);
    const between = justifyContent === "space_between" && spare > 0 && kids.length > 1 ? spare / (kids.length - 1) : 0;
    let at = (node.type === "row" ? inner.x : inner.y) + offset(justifyContent, spare);
    for (const c of kids) {
      if (node.type === "row") {
        c.x = at;
        c.y = inner.y + offset(alignItems, inner.h - c.h);
      } else {
        c.y = at;
        c.x = inner.x + offset(alignItems, inner.w - c.w);
      }
      at += c[along] + gap + between;
    }
  } else if (node.type === "grid") {
    for (const c of kids) {
      c.x = box.x + sum(box.columns.slice(0, c.col)) + c.col * gap;
      c.y = box.y + sum(box.rowHeights.slice(0, c.row)) + c.row * gap;
    }
  } else {
    for (const c of kids) {
      c.x = box.x;
      c.y = box.y + TAB.height;
    }
  }
  kids.forEach(places);
}

const px = (/** @type {number} */ n) => Math.round(n * 10) / 10;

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
      const columns = box.columns.map((w, col) => Math.max(w, max(kids.filter((c) => c.col === col).map((c) => c.w))));
      const rows = box.rowHeights.map((h, row) => Math.max(h, max(kids.filter((c) => c.row === row).map((c) => c.h))));
      return { w: sum(columns) + gaps(columns.length, gap), h: sum(rows) + gaps(rows.length, gap) };
    }
    case "text": return { w: 0, h: (box.lines?.length ?? 0) * LINE };
    case "button": return { w: 0, h: BUTTON.height };
    case "space": return { w: 0, h: 0 };
  }
}

/** @param {string} text */
const unmeasured = (text) => [...new Set(split(oneLine(text)).filter((g) => UNSUPPORTED.test(g) || advance(g, METRICS).guessed))];

/** @param {Box} box @param {Problem[]} problems */
function inspect(box, problems) {
  const { node, path } = box;
  const add = (/** @type {Problem["kind"]} */ kind, /** @type {string} */ detail) => problems.push({ kind, path, detail });
  if (node.type === "text") {
    box.lines = textLines(box);
    const whole = oneLine(node.text);
    if (!node.props.wrap && box.w > 0 && box.lines[0] !== whole) add("clipped", `${JSON.stringify(whole)} needs ${textWidth(whole)} px, has ${px(box.w)}`);
  } else if (node.type === "button") {
    const whole = oneLine(node.text);
    const cut = truncate(whole, METRICS, SIZE, Math.max(0, box.w - 2 * BUTTON.padX));
    box.lines = [cut.text];
    if (cut.clipped && box.w > 0) add("clipped", `${JSON.stringify(whole)} needs ${textWidth(whole) + 2 * BUTTON.padX} px, has ${px(box.w)}`);
  }
  if (node.type !== "space" && (box.w <= 0 || box.h <= 0)) add("empty", `${px(box.w)}x${px(box.h)}`);
  else {
    const need = needs(box);
    if (need.w > box.w + 0.01) add("overflow", `content needs ${px(need.w)} px wide, has ${px(box.w)}`);
    if (need.h > box.h + 0.01 && !node.props.scroll) add("overflow", `content needs ${px(need.h)} px high, has ${px(box.h)}`);
  }
  for (const text of [node.text, ...(node.props.labels ?? [])]) {
    const odd = unmeasured(text);
    if (odd.length) add("unmeasured", `${JSON.stringify(odd.join(""))} has no known width`);
  }
  for (const c of box.children) inspect(c, problems);
}

/**
 * Lays a tree out in a cell: the root is a child of a column the size of the cell.
 * @param {UiNode} node
 * @param {{ width: number, height: number }} cell
 * @returns {{ root: Box, problems: Problem[] }}
 */
export function solve(node, cell) {
  const root = tree(node, node.type);
  across(root, cell.width);
  widths(root);
  upright(root, cell.height);
  places(root);
  /** @type {Problem[]} */
  const problems = [];
  if (root.w > cell.width) problems.push({ kind: "overflow", path: root.path, detail: `${px(root.w)} px wide, the cell has ${cell.width}` });
  if (root.h > cell.height) problems.push({ kind: "overflow", path: root.path, detail: `${px(root.h)} px high, the cell has ${cell.height}` });
  inspect(root, problems);
  return { root, problems };
}
