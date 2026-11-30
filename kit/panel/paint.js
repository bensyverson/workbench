// A solved box and what is in it, drawn: the picture's look, which shows where things are, not how a page would.

import { SCROLLBAR } from "./layout.js";
import { LINE } from "./measure.js";
import { EDGES } from "./props.js";

/** @import { Box, Rect } from "./panel.js" */
/** @import { Canvas, Ink } from "./canvas.js" */

/**
 * Which child each tabs box shows (the first if absent), and the offset from the solver's places to the picture's.
 * @typedef {{ tabs: Map<Box, number>, dx: number, dy: number }} View
 */

const moved = (/** @type {Rect} */ r, /** @type {View} */ { dx, dy }) => ({ x: r.x + dx, y: r.y + dy, w: r.w, h: r.h });

/** @param {Rect} a @param {Rect | undefined} b */
const within = (a, b) => {
  if (!b) return a;
  const x = Math.max(a.x, b.x);
  const y = Math.max(a.y, b.y);
  return { x, y, w: Math.max(0, Math.min(a.x + a.w, b.x + b.w) - x), h: Math.max(0, Math.min(a.y + a.h, b.y + b.h) - y) };
};

/** Whether the box scrolls over more than it shows. @param {Box} box */
export const overfull = (box) => box.content !== undefined && box.content > box.h + 0.01;

/** The children a view shows: of a tabs box, one. @param {Box} box @param {View} view */
export const shown = (box, view) => (box.type === "tabs" ? box.children.slice(view.tabs.get(box) ?? 0).slice(0, 1) : box.children);

/** @param {Canvas} c @param {Box} box @param {View} view */
function content(c, box, view) {
  const { props } = box;
  const r = moved(box, view);
  const line = (/** @type {{ text: string, x: number, y: number }} */ l, /** @type {Ink} */ color, /** @type {boolean | undefined} */ bold) => c.text(l.x + view.dx, l.y + view.dy, l.text, color, bold);
  if (box.type === "text") {
    for (const l of box.lines ?? []) line(l, props.color ?? "ink", props.bold);
  } else if (box.type === "button") {
    if (props.disabled) c.fill(r, "shade");
    c.stroke(r, props.disabled ? "hair" : props.tone ?? "dim");
    for (const l of box.lines ?? []) line(l, props.disabled ? "dim" : props.tone ?? "ink", false);
  } else if (box.type === "slider" || box.type === "meter") {
    const { min = 0, max = 1, value = 0 } = props;
    const part = max > min ? Math.min(1, Math.max(0, (value - min) / (max - min))) : 0;
    if (box.type === "meter") {
      c.stroke({ x: r.x, y: r.y + 2, w: r.w, h: r.h - 4 }, "dim");
      c.fill({ x: r.x, y: r.y + 3, w: r.w * part, h: r.h - 6 }, props.tone ?? "dim");
    } else {
      const middle = r.y + Math.floor(r.h / 2);
      const knob = Math.min(5, r.w);
      c.fill({ x: r.x, y: middle - 1.5, w: r.w, h: 3 }, "hair");
      c.fill({ x: r.x, y: middle - 1.5, w: r.w * part, h: 3 }, props.disabled ? "dim" : "accent");
      c.fill({ x: r.x + Math.max(0, r.w - knob) * part, y: r.y + 1.5, w: knob, h: r.h - 3 }, props.disabled ? "dim" : "ink");
    }
  } else if (box.type === "tabs") {
    const on = view.tabs.get(box) ?? 0;
    (box.strip ?? []).forEach((tab, i) => {
      if (i === on) c.fill(moved(tab, view), "shade");
      line(tab.label, i === on ? "ink" : "dim", i === on);
      if (i === on) c.fill({ x: tab.x + view.dx, y: tab.y + tab.h - 1 + view.dy, w: tab.w, h: 1 }, "ink");
    });
  }
}

/**
 * Draws a box and what it holds. A scrolling box lets be seen only what is inside it.
 * @param {Canvas} c
 * @param {Box} box
 * @param {View} view
 * @param {Rect} [clip]
 */
export function paint(c, box, view, clip) {
  const { props } = box;
  const r = moved(box, view);
  c.clip(clip);
  if (props.background) c.fill(r, props.background);
  content(c, box, view);
  const edges = props.line === true ? EDGES : [props.line].flat().filter((e) => e !== undefined);
  for (const edge of edges) {
    const along = edge === "top" || edge === "bottom";
    c.fill({ x: edge === "right" ? r.x + r.w - 1 : r.x, y: edge === "bottom" ? r.y + r.h - 1 : r.y, w: along ? r.w : 1, h: along ? 1 : r.h }, "hair");
  }
  const inner = props.scroll ? within(r, clip) : clip;
  for (const child of shown(box, view)) paint(c, child, view, inner);
  if (overfull(box)) {
    // The bar at its start, in the gutter the solver keeps for it.
    c.clip(clip);
    const total = /** @type {number} */ (box.content);
    const bar = { x: r.x + r.w - SCROLLBAR, y: r.y, w: SCROLLBAR };
    c.fill({ ...bar, h: r.h }, "shade");
    c.fill({ ...bar, h: Math.min(r.h, Math.max(LINE, (r.h * r.h) / total)) }, "edge");
  }
}
