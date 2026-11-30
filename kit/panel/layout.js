// Where every box goes: widths first, then heights and places, so wrapped text can make its box taller.
//
// A box is "definite" on an axis when its size there does not come from its content. Fill children share what is
// left of a definite box; in a box that is as large as its content they take their content's size.

import { LINE, exactWidth, textWidth, truncate, wrap } from "./measure.js";
import { childrenOf } from "./ui.js";

/** @import { Cell, PanelNode, Size } from "./panel.js" */

export const BAR = 15;
/** The width of a scroll bar, kept at the right of every box with `scroll`: a page's bar must be exactly this. */
export const SCROLLBAR = 8;
export const BUTTON = Object.freeze({ padX: 8, height: 19 });
export const TAB = Object.freeze({ padX: 6, height: 19 });

/**
 * A box while it is being solved. `lines` are a text's or a button's shown strings.
 * @typedef {{
 *   node: PanelNode, path: string, parent: Work | null, col: number, x: number, y: number, w: number, h: number,
 *   defW: boolean, defH: boolean, children: Work[], lines: string[], columns: number[],
 *   natural?: number, content?: number,
 * }} Work
 */

export const sum = (/** @type {number[]} */ list) => list.reduce((a, b) => a + b, 0);
export const max = (/** @type {number[]} */ list) => list.reduce((a, b) => Math.max(a, b), 0);
export const gaps = (/** @type {number} */ count, /** @type {number} */ gap) => Math.max(0, count - 1) * gap;
/** @param {Size} size @returns {number} the weight of a fill size, 0 for any other */
export const weight = (size) => (size === "fill" ? 1 : typeof size === "object" ? size.fill : 0);
const clean = (/** @type {string} */ s) => s.replaceAll("\t", " ");
export const oneLine = (/** @type {string} */ s) => clean(s).replace(/\r?\n/g, " ");

/** @param {PanelNode} node */
export function pads(node) {
  const pad = node.props.pad ?? 0;
  return Array.isArray(pad) ? { y: pad[0], x: pad[1] } : { x: pad, y: pad };
}

/** The width a box keeps from its children for its scroll bar, whether or not it has one yet, so nothing moves when a list grows. @param {PanelNode} node */
export const gutter = (node) => (node.props.scroll ? SCROLLBAR : 0);

const FILL_WIDE = ["row", "col", "grid", "gridRow", "tabs", "slider", "meter"];
/** @param {PanelNode} node @returns {Size} */
export const widthOf = (node) => node.props.width ?? (FILL_WIDE.includes(node.type) ? "fill" : "fit");
/** @param {PanelNode} node @returns {Size} */
export const heightOf = (node) => node.props.height ?? (node.type === "slider" || node.type === "meter" ? BAR : "fit");

/**
 * @param {PanelNode} node
 * @param {string} path
 * @param {Work | null} parent
 * @param {number} col
 * @returns {Work}
 */
function tree(node, path, parent, col) {
  /** @type {Work} */
  const box = { node, path, parent, col, x: 0, y: 0, w: 0, h: 0, defW: false, defH: false, children: [], lines: [], columns: [] };
  box.children = childrenOf(node, path).map(([child, at, i]) => tree(child, at, box, i));
  return box;
}

export const stripWidth = (/** @type {PanelNode} */ node) => sum((node.props.labels ?? []).map((l) => textWidth(l) + 2 * TAB.padX));

/** The width a box would take with all the room it wants. @param {Work} box @returns {number} */
const naturalWidth = (box) => (box.natural ??= wantedWidth(box));

/** @param {Work} box @returns {number} */
function wantedWidth(box) {
  const { node } = box;
  const size = widthOf(node);
  if (typeof size === "number") return size;
  const { x } = pads(node);
  const gap = node.props.gap ?? 0;
  const kids = box.children.map(naturalWidth);
  switch (node.type) {
    case "text": return node.props.wrap ? max(clean(node.text).split("\n").map(textWidth)) : textWidth(oneLine(node.text));
    case "button": return textWidth(oneLine(node.text)) + 2 * BUTTON.padX;
    case "space": case "slider": case "meter": return 0;
    case "row": return sum(kids) + gaps(kids.length, gap) + 2 * x + gutter(node);
    case "col": return max(kids) + 2 * x + gutter(node);
    case "tabs": return Math.max(stripWidth(node), max(kids));
    case "gridRow": return sum(kids);
    case "grid": {
      const columns = naturalColumns(box);
      return sum(columns) + gaps(columns.length, gap) + 2 * x;
    }
  }
}

/** @param {Work} box a grid @returns {number[]} */
function naturalColumns(box) {
  const cells = box.children.flatMap((row) => row.children);
  return (box.node.props.columns ?? []).map((size, col) =>
    typeof size === "number" ? size : max(cells.filter((c) => c.col === col).map(naturalWidth)));
}

/**
 * The sizes of things side by side along one axis.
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

/** A width across a box: fixed as asked, fill all of it, fit no wider than it. @param {Work} box @param {number} room */
function across(box, room) {
  const size = widthOf(box.node);
  box.w = typeof size === "number" ? size : weight(size) ? room : Math.min(naturalWidth(box), room);
  box.defW = size !== "fit";
}

/** Gives a box's descendants their widths; the box has its own. @param {Work} box */
function widths(box) {
  const { node } = box;
  const inner = Math.max(0, box.w - 2 * pads(node).x - gutter(node));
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

/** The lines a text shows at its width. @param {Work} box @returns {string[]} */
function textLines(box) {
  const { node } = box;
  if (!node.props.wrap) return [truncate(oneLine(node.text), box.w).text];
  if (box.w <= 0) return [];
  const all = clean(node.text).split("\n").flatMap((s) => (s ? wrap(s, box.w) : [""]));
  const { maxLines } = node.props;
  if (maxLines === undefined || all.length <= maxLines) return all;
  const shown = all.slice(0, maxLines);
  shown[maxLines - 1] = truncate(`${shown[maxLines - 1]}…`, box.w).text;
  return shown;
}

/** @param {Work} box @returns {number} the height a box takes in its parent's column, at its width */
const naturalHeight = (box) => {
  const size = heightOf(box.node);
  return typeof size === "number" ? size : contentHeight(box);
};

/**
 * What a box's content needs, whatever height it was given. Widths are settled before the first call.
 * @param {Work} box
 * @returns {number}
 */
const contentHeight = (box) => (box.content ??= wantedHeight(box));

/** @param {Work} box @returns {number} */
function wantedHeight(box) {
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

/** A height across a box: fixed as asked, fill all of it, fit its content. @param {Work} box @param {number} room */
function upright(box, room) {
  const size = heightOf(box.node);
  box.h = typeof size === "number" ? size : weight(size) ? room : contentHeight(box);
  box.defH = size !== "fit";
}

/** Gives a box's descendants their heights and places; the box has its own. @param {Work} box */
function places(box) {
  const { node, children: kids } = box;
  const pad = pads(node);
  const gap = node.props.gap ?? 0;
  const inner = { x: box.x + pad.x, y: box.y + pad.y, w: Math.max(0, box.w - 2 * pad.x - gutter(node)), h: Math.max(0, box.h - 2 * pad.y) };
  const { justifyContent, alignItems, scroll } = node.props;
  const overfull = scroll && contentHeight(box) > box.h;
  if (node.type === "col") {
    const items = kids.map((c) => ({ size: heightOf(c.node), natural: naturalHeight(c) }));
    // A scrolling box whose content is taller than it has nothing left to share.
    const definite = box.defH && !overfull;
    const got = definite || !scroll ? share(items, inner.h - gaps(items.length, gap), definite) : items.map((i) => (typeof i.size === "number" ? i.size : i.natural));
    kids.forEach((c, i) => {
      c.h = got[i];
      c.defH = typeof items[i].size === "number" || (weight(items[i].size) > 0 && definite);
    });
  } else if (node.type === "row") {
    for (const c of kids) upright(c, overfull ? contentHeight(box) - 2 * pad.y : inner.h);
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
        c.x = Math.round(at);
        c.y = inner.y + offset(alignItems, inner.h - c.h);
      } else {
        c.y = Math.round(at);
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
  if (node.type === "text") box.lines = textLines(box);
  else if (node.type === "button") box.lines = [truncate(oneLine(node.text), Math.max(0, box.w - 2 * BUTTON.padX)).text];
  kids.forEach(places);
}

/**
 * Lays a tree out in a cell: the root is a child of a column the size of the cell.
 * @param {PanelNode} node
 * @param {Cell} cell
 * @returns {Work}
 */
export function layout(node, cell) {
  const root = tree(node, node.type, null, 0);
  across(root, cell.width);
  widths(root);
  upright(root, cell.height);
  places(root);
  return root;
}

/** Where a line of `text` goes across a box, by its align. @param {Work} box @param {string} text */
export function lineAt(box, text) {
  const w = textWidth(text);
  if (box.node.type === "button") {
    const x = box.x + Math.max(BUTTON.padX, Math.floor((box.w - w) / 2));
    return { text, x, y: box.y + Math.floor((box.h - LINE) / 2), w };
  }
  const spare = Math.max(0, box.w - Math.ceil(exactWidth(text) - 1e-6));
  return { text, x: box.x + offset(box.node.props.align, spare), y: box.y, w };
}
