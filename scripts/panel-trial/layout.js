// Where every box goes: widths first, then heights and places. Trial code.
// No Node built-ins and no browser: text is measured with the preview spike's estimator.
//
// A box is "definite" on an axis when its size there does not come from its content. Fill children share what is
// left of a definite box; in a box that is as large as its content they take their content's size.

import { split, truncate, width, wrap } from "../preview-spike/estimate.js";

export const SIZE = 11;
export const LINE = 15;
export const BAR = 15;
export const BUTTON = { padX: 8, height: 19 };
export const TAB = { padX: 6, height: 19 };

/** The ranges the spike's nominal advance stands for: Latin, Greek, Cyrillic and punctuation. */
const COVERED = [[0x20, 0x7e], [0xa0, 0x24f], [0x370, 0x3ff], [0x400, 0x52f], [0x1e00, 0x1eff], [0x2010, 0x205e], [0x20a0, 0x20c0]];
/** @type {import("../preview-spike/estimate.js").Metrics} */
export const METRICS = {
  table: Object.fromEntries(COVERED.flatMap(([lo, hi]) => Array.from({ length: hi - lo + 1 }, (_, i) => [String.fromCodePoint(lo + i), 0.62]))),
  narrow: 1,
  wide: 1,
  emoji: 1.37,
};

/** @typedef {import("./ui.js").UiNode} UiNode */
/** @typedef {import("./ui.js").Size} Size */
/**
 * @typedef {{
 *   node: UiNode, type: string, path: string, parent: Box | null, x: number, y: number, w: number, h: number,
 *   defW: boolean, defH: boolean, children: Box[], lines?: string[], col: number, columns: number[],
 * }} Box
 */

export const sum = (/** @type {number[]} */ list) => list.reduce((a, b) => a + b, 0);
export const max = (/** @type {number[]} */ list) => list.reduce((a, b) => Math.max(a, b), 0);
export const gaps = (/** @type {number} */ count, /** @type {number} */ gap) => Math.max(0, count - 1) * gap;
/** @param {Size} size @returns {number} the weight of a fill size, 0 for any other */
export const weight = (size) => (size === "fill" ? 1 : typeof size === "object" ? size.fill : 0);
export const textWidth = (/** @type {string} */ s) => Math.ceil(width(s, METRICS, SIZE) - 1e-6);
const clean = (/** @type {string} */ s) => s.replaceAll("\t", " ");
export const oneLine = (/** @type {string} */ s) => clean(s).replace(/\r?\n/g, " ");
export const graphemes = split;

/** @param {UiNode} node */
export function pads(node) {
  const pad = node.props.pad ?? 0;
  return Array.isArray(pad) ? { y: pad[0], x: pad[1] } : { x: pad, y: pad };
}

/** @param {UiNode} node @returns {Size} */
export function widthOf(node) {
  return node.props.width ?? (["row", "col", "grid", "gridRow", "tabs", "slider", "meter"].includes(node.type) ? "fill" : "fit");
}
/** @param {UiNode} node @returns {Size} */
export const heightOf = (node) => node.props.height ?? (node.type === "slider" || node.type === "meter" ? BAR : "fit");

/**
 * A grid cell is named by its column, so a path's last index counts empty cells too.
 * @param {UiNode} node
 * @param {string} path
 * @param {Box | null} [parent]
 * @param {number} [col]
 * @returns {Box}
 */
export function tree(node, path, parent = null, col = 0) {
  /** @type {Box} */
  const box = { node, type: node.type, path, parent, x: 0, y: 0, w: 0, h: 0, defW: false, defH: false, children: [], col, columns: [] };
  const child = (/** @type {UiNode} */ c, /** @type {number} */ i) => tree(c, `${path}/${c.type}[${i}]`, box, i);
  box.children = node.type === "gridRow"
    ? node.cells.flatMap((c, i) => (c ? [child(c, i)] : []))
    : node.children.map(child);
  return box;
}

/** The width a box would take with all the room it wants. @param {Box} box @returns {number} */
export function naturalWidth(box) {
  const { node } = box;
  const size = widthOf(node);
  if (typeof size === "number") return size;
  const { x } = pads(node);
  const gap = node.props.gap ?? 0;
  const kids = box.children.map(naturalWidth);
  switch (node.type) {
    case "text": return max(clean(node.text).split("\n").map((s) => textWidth(node.props.wrap ? s : oneLine(node.text))));
    case "button": return textWidth(oneLine(node.text)) + 2 * BUTTON.padX;
    case "space": case "slider": case "meter": return 0;
    case "row": return sum(kids) + gaps(kids.length, gap) + 2 * x;
    case "col": return max(kids) + 2 * x;
    case "tabs": return Math.max(stripWidth(node), max(kids));
    case "gridRow": return sum(kids);
    case "grid": {
      const columns = naturalColumns(box);
      return sum(columns) + gaps(columns.length, gap) + 2 * x;
    }
  }
}

export const stripWidth = (/** @type {UiNode} */ node) => sum((node.props.labels ?? []).map((l) => textWidth(l) + 2 * TAB.padX));

/** @param {Box} box a grid */
function naturalColumns(box) {
  const cells = box.children.flatMap((row) => row.children);
  return (box.node.props.columns ?? []).map((size, col) =>
    typeof size === "number" ? size : max(cells.filter((c) => c.col === col).map(naturalWidth)));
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
export function across(box, room) {
  const size = widthOf(box.node);
  box.w = typeof size === "number" ? size : weight(size) ? room : Math.min(naturalWidth(box), room);
  box.defW = size !== "fit";
}

/** Gives a box's descendants their widths; the box has its own. @param {Box} box */
export function widths(box) {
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
    box.columns = share(sizes.map((size, i) => ({ size, natural: natural[i] })), inner - gaps(sizes.length, gap), box.defW);
    for (const row of box.children) {
      row.w = Math.max(inner, sum(box.columns) + gaps(box.columns.length, gap));
      row.defW = true;
      for (const c of row.children) across(c, box.columns[c.col]);
    }
  } else if (node.type !== "gridRow") {
    for (const c of box.children) across(c, inner);
  }
  box.children.forEach(widths);
}

/** The lines a text shows at its width. @param {Box} box */
export function textLines(box) {
  const { node } = box;
  if (!node.props.wrap) return [truncate(oneLine(node.text), METRICS, SIZE, box.w).text];
  if (box.w <= 0) return [];
  const all = clean(node.text).split("\n").flatMap((s) => (s ? wrap(s, METRICS, SIZE, box.w).map((l) => l.trimEnd()) : [""]));
  const { maxLines } = node.props;
  if (maxLines === undefined || all.length <= maxLines) return all;
  const shown = all.slice(0, maxLines);
  shown[maxLines - 1] = truncate(`${shown[maxLines - 1]}…`, METRICS, SIZE, box.w).text;
  return shown;
}

/** The height a box takes from its content, at its width. @param {Box} box @returns {number} */
export function naturalHeight(box) {
  const size = heightOf(box.node);
  if (typeof size === "number") return size;
  return contentHeight(box);
}

/** @param {Box} box @returns {number} */
export function contentHeight(box) {
  const { node } = box;
  const { y } = pads(node);
  const gap = node.props.gap ?? 0;
  const kids = () => box.children.map(naturalHeight);
  switch (node.type) {
    case "text": return textLines(box).length * LINE;
    case "button": return BUTTON.height;
    case "slider": case "meter": return BAR;
    case "space": return 0;
    case "row": return max(kids()) + 2 * y;
    case "gridRow": return max(kids());
    case "col": case "grid": return sum(kids()) + gaps(box.children.length, gap) + 2 * y;
    case "tabs": return TAB.height + max(kids());
  }
}

const offset = (/** @type {string | undefined} */ how, /** @type {number} */ spare) => (spare <= 0 ? 0 : how === "center" ? Math.floor(spare / 2) : how === "end" ? spare : 0);

/** A height across a box: fixed as asked, fill all of it, fit its content. @param {Box} box @param {number} room */
export function upright(box, room) {
  const size = heightOf(box.node);
  box.h = typeof size === "number" ? size : weight(size) ? room : contentHeight(box);
  box.defH = size !== "fit";
}

/** Gives a box's descendants their heights and places; the box has its own. @param {Box} box */
export function places(box) {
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
    let y = inner.y;
    for (const row of kids) {
      row.x = inner.x;
      row.y = y;
      row.h = contentHeight(row);
      y += row.h + gap;
      for (const c of row.children) {
        upright(c, row.h);
        c.x = row.x + sum(box.columns.slice(0, c.col)) + c.col * gap;
        c.y = row.y;
      }
    }
  } else if (node.type === "tabs") {
    for (const c of kids) {
      c.x = box.x;
      c.y = box.y + TAB.height;
    }
  }
  kids.forEach(places);
}
