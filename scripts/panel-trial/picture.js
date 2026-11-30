// A picture of a solved panel at 2x in a bitmap font, with only the problems outlined and numbered as the text
// numbers them. It shows where things are and what is broken, not how a page would look. Trial code.

import { canvas } from "../preview-spike/draw.js";
import { width as measure } from "../preview-spike/estimate.js";
import { FONT } from "../../kit/panel/font.js";
import { BUTTON, LINE, METRICS, SIZE, TAB, textWidth } from "./layout.js";
import { group, hidden } from "./report.js";

/** @typedef {import("./layout.js").Box} Box */
/** @typedef {import("../preview-spike/draw.js").Rect} Rect */

export const MARK = "mark";
/** The theme's color names, and one no panel can use, for problems. @type {Record<string, [number, number, number]>} */
export const COLORS_RGB = {
  paper: [255, 255, 255], ink: [24, 24, 24], dim: [118, 118, 118], hair: [200, 200, 200], shade: [236, 236, 236],
  accent: [0, 92, 197], good: [24, 122, 48], warn: [168, 100, 0], bad: [150, 28, 28], [MARK]: [228, 0, 196],
};

const SCALE = 2;
/** Room around the cell, in layout px, for outlines and numbers. */
const MARGIN = 10;
const EDGES = ["top", "right", "bottom", "left"];

const image = (/** @type {number} */ n) => Math.round(n * SCALE);
/** A box's rect in image px. @param {Rect} r @returns {Rect} */
const at = (r) => ({ x: image(r.x + MARGIN), y: image(r.y + MARGIN), w: image(r.w), h: image(r.h) });

/** @typedef {ReturnType<typeof canvas>} Canvas */

/** One line of text with its top left at a place in layout px. @param {Canvas} c @param {number} x @param {number} y @param {string} text @param {string} color @param {boolean} [bold] */
function write(c, x, y, text, color, bold) {
  const top = image(y + MARGIN) + Math.floor((image(LINE) - FONT.height) / 2);
  const advance = (/** @type {string} */ g) => measure(g, METRICS, SIZE * SCALE);
  for (const shift of bold ? [0, 1] : [0]) c.text(image(x + MARGIN) + shift, top, text, color, advance);
}

/** @param {Canvas} c @param {Box} box */
function content(c, box) {
  const { node } = box;
  const { props } = node;
  if (box.type === "text") {
    (box.lines ?? []).forEach((line, i) => {
      const spare = Math.max(0, box.w - textWidth(line));
      const shift = props.align === "end" ? spare : props.align === "center" ? Math.floor(spare / 2) : 0;
      write(c, box.x + shift, box.y + i * LINE, line, props.color ?? "ink", props.bold);
    });
  } else if (box.type === "button") {
    const edge = props.disabled ? "hair" : props.tone ?? "dim";
    if (props.disabled) c.fill(at(box), "shade");
    c.stroke(at(box), edge);
    const label = box.lines?.[0] ?? "";
    write(c, box.x + Math.max(BUTTON.padX, Math.floor((box.w - textWidth(label)) / 2)), box.y + (box.h - LINE) / 2, label, props.disabled ? "dim" : props.tone ?? "ink");
  } else if (box.type === "slider" || box.type === "meter") {
    const { min = 0, max = 1, value = 0 } = props;
    const part = max > min ? Math.min(1, Math.max(0, (value - min) / (max - min))) : 0;
    const r = at(box);
    if (box.type === "meter") {
      c.fill({ x: r.x, y: r.y + 6, w: Math.round(r.w * part), h: r.h - 12 }, props.tone ?? "dim");
      c.stroke({ x: r.x, y: r.y + 4, w: r.w, h: r.h - 8 }, "dim");
    } else {
      const color = props.disabled ? "hair" : "accent";
      const middle = r.y + Math.floor(r.h / 2);
      c.fill({ x: r.x, y: middle - 3, w: r.w, h: 6 }, "hair");
      c.fill({ x: r.x, y: middle - 3, w: Math.round(r.w * part), h: 6 }, color);
      c.fill({ x: r.x + Math.round(Math.max(0, r.w - 10) * part), y: r.y + 3, w: Math.min(10, r.w), h: r.h - 6 }, props.disabled ? "dim" : "ink");
    }
  }
}

/** @param {Canvas} c @param {Box} box @param {number} shown  the tab a tabs box shows */
function strip(c, box, shown) {
  let x = box.x;
  (box.node.props.labels ?? []).forEach((label, i) => {
    const w = textWidth(label) + 2 * TAB.padX;
    if (i === shown) c.fill(at({ x, y: box.y, w, h: TAB.height }), "shade");
    write(c, x + TAB.padX, box.y + 2, label, i === shown ? "ink" : "dim", i === shown);
    if (i === shown) c.fill(at({ x, y: box.y + TAB.height - 1, w, h: 1 }), "ink");
    x += w;
  });
}

/**
 * @param {Canvas} c
 * @param {Box} box
 * @param {Map<Box, number>} tabs  the tab each tabs box shows, the first if absent
 * @param {Rect | undefined} clip  what a scrolling box around this one lets be seen
 */
function paint(c, box, tabs, clip) {
  const { props } = box.node;
  const r = at(box);
  c.clip(clip);
  if (props.background) c.fill(r, props.background);
  content(c, box);
  const edges = props.line === true ? EDGES : [props.line].flat().filter(Boolean);
  for (const edge of edges) {
    const along = edge === "top" || edge === "bottom";
    c.fill({ x: edge === "right" ? r.x + r.w - SCALE : r.x, y: edge === "bottom" ? r.y + r.h - SCALE : r.y, w: along ? r.w : SCALE, h: along ? SCALE : r.h }, "hair");
  }
  let inner = clip;
  if (props.scroll) {
    const top = Math.max(r.y, clip?.y ?? r.y);
    inner = { x: r.x, y: top, w: r.w, h: Math.max(0, Math.min(r.y + r.h, clip ? clip.y + clip.h : r.y + r.h) - top) };
  }
  if (box.type === "tabs") {
    const shown = tabs.get(box) ?? 0;
    strip(c, box, shown);
    if (box.children[shown]) paint(c, box.children[shown], tabs, inner);
  } else {
    for (const child of box.children) paint(c, child, tabs, inner);
  }
}

/** Whether every tabs box around this one shows the child that leads to it. @param {Box} box @param {Map<Box, number>} tabs @returns {boolean} */
function onShow(box, tabs) {
  const { parent } = box;
  if (!parent) return true;
  if (parent.type === "tabs" && parent.children.indexOf(box) !== (tabs.get(parent) ?? 0)) return false;
  return onShow(parent, tabs);
}

/** How far the drawing reaches, in layout px; a scrolling box holds its own. @param {Box} box @param {Map<Box, number>} tabs @returns {{ right: number, bottom: number }} */
function reach(box, tabs) {
  const kids = box.node.props.scroll ? [] : box.children.filter((c) => onShow(c, tabs)).map((c) => reach(c, tabs));
  return { right: Math.max(box.x + box.w, ...kids.map((k) => k.right)), bottom: Math.max(box.y + box.h, ...kids.map((k) => k.bottom)) };
}

/**
 * Outlines each problem's boxes and writes its number once beside the first. A box scrolled out of sight is
 * marked "↓" and the number at the bottom of the box that scrolls.
 * @param {Canvas} c
 * @param {ReturnType<typeof group>} groups
 * @param {Map<Box, Box>} gone
 * @param {Map<Box, number>} tabs
 * @param {number} imageWidth
 * @returns {number[]} the numbers marked
 */
function mark(c, groups, gone, tabs, imageWidth) {
  c.clip();
  /** @type {Rect[]} */
  const taken = [];
  /** @param {string} label @param {number} x @param {number} y */
  const tag = (label, x, y) => {
    const place = { x: Math.max(0, Math.min(x, imageWidth - label.length * FONT.width - 4)), y: Math.max(0, y), w: label.length * FONT.width + 4, h: FONT.height };
    const hits = () => taken.some((t) => place.x < t.x + t.w && t.x < place.x + place.w && place.y < t.y + t.h && t.y < place.y + place.h);
    while (hits()) {
      if (place.x >= place.w + 2) place.x -= place.w + 2;
      else place.y += place.h + 2;
    }
    taken.push(place);
    c.fill(place, MARK);
    c.text(place.x + 2, place.y, label, "paper");
  };
  /** @type {number[]} */
  const marked = [];
  for (const g of groups) {
    const here = g.boxes.filter((b) => onShow(b, tabs));
    if (!here.length) continue;
    marked.push(g.number);
    const seen = here.filter((b) => !gone.has(b));
    for (const box of seen) {
      const r = at(box);
      const out = { x: r.x - 2, y: r.y - 2, w: Math.max(r.w, 2) + 4, h: Math.max(r.h, 2) + 4 };
      c.stroke(out, MARK);
      c.stroke({ x: out.x + 1, y: out.y + 1, w: out.w - 2, h: out.h - 2 }, MARK);
    }
    if (seen.length) {
      const r = at(seen[0]);
      tag(String(g.number), r.x + r.w + 2, r.y);
    } else {
      const r = at(/** @type {Box} */ (gone.get(here[0])));
      tag(`↓${g.number}`, r.x + r.w, r.y + r.h - FONT.height);
    }
  }
  return marked;
}

/** @param {Box} box @returns {Box[]} the tabs boxes of a tree */
const tabbed = (box) => [...(box.type === "tabs" ? [box] : []), ...box.children.flatMap(tabbed)];

/**
 * One picture with every tabs box on its first child, then one for each other tab.
 * @param {Box} root
 * @param {import("./problems.js").Problem[]} problems
 * @param {{ width: number, height: number }} cell
 * @returns {{ suffix: string, image: import("../preview-spike/png.js").Image, numbers: number[] }[]}
 */
export function pictures(root, problems, cell) {
  const all = tabbed(root);
  /** @type {{ suffix: string, tabs: Map<Box, number> }[]} */
  const views = [{ suffix: "", tabs: new Map() }];
  all.forEach((box, t) => {
    for (let i = 1; i < box.children.length; i++) {
      /** @type {Map<Box, number>} */
      const tabs = new Map([[box, i]]);
      for (let b = box; b.parent; b = b.parent) if (b.parent.type === "tabs") tabs.set(b.parent, b.parent.children.indexOf(b));
      views.push({ suffix: `${all.length > 1 ? `tabs${t + 1}-` : ""}tab${i + 1}`, tabs });
    }
  });
  const groups = group(root, problems);
  const gone = hidden(root);
  return views.map(({ suffix, tabs }) => {
    // What spills past the cell is drawn, up to a second cell's worth, so it can be seen.
    const far = reach(root, tabs);
    const width = Math.ceil(Math.min(Math.max(far.right, cell.width), 2 * cell.width)) + 2 * MARGIN;
    const height = Math.ceil(Math.min(Math.max(far.bottom, cell.height), 2 * cell.height)) + 2 * MARGIN;
    const c = canvas(width * SCALE, height * SCALE, 1, FONT, COLORS_RGB);
    paint(c, root, tabs, undefined);
    c.clip();
    const frame = at({ x: 0, y: 0, w: cell.width, h: cell.height });
    for (const out of [1, 2]) c.stroke({ x: frame.x - out, y: frame.y - out, w: frame.w + 2 * out, h: frame.h + 2 * out }, "dim", true);
    const numbers = mark(c, groups, gone, tabs, width * SCALE);
    return { suffix, image: c.image(), numbers };
  });
}
