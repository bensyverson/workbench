// A picture of an inspected panel as PNG bytes: the cell as a person first sees it, with what spills past its edge,
// and beside it all that each scrolling box holds. Only problems are outlined, numbered as the text numbers them.

import { PALETTE, canvas } from "./canvas.js";
import { LINE } from "./measure.js";
import { overfull, paint, shown } from "./paint.js";
import { png } from "./png.js";
import { every, hidden } from "./tree.js";

/** @import { Box, Inspected, Problem, Rect } from "./panel.js" */
/** @import { Canvas } from "./canvas.js" */
/** @import { View } from "./paint.js" */

export { PALETTE };

/** Room around the drawing for outlines and numbers, and between the cell and what is drawn beside it. */
const MARGIN = 10;
const GAP = 16;
/** The most that is drawn along one side, in layout px: a longer list says it is cut. */
const LIMIT = 4000;
const TAG = 10;
/** The most pictures of one panel: each tab past the first takes one, and a picture can be megabytes. */
const PICTURES = 32;

/**
 * One picture. `suffix` is "" for the first tab of every tabs box, else a name for the tab shown. `problems` are the
 * numbers marked in it, and `cut` says the content was too long to draw whole. `undrawn`, on the first picture, names
 * the tabs past the limit of pictures, which have none.
 * @typedef {{ suffix: string, png: Uint8Array, width: number, height: number, problems: number[], cut: boolean, undrawn: string[] }} Picture
 */

/** The boxes a view shows. @param {Box} box @param {View} view @returns {Box[]} */
const visible = (box, view) => [box, ...shown(box, view).flatMap((c) => visible(c, view))];

/** How far the first drawing reaches; a scrolling box holds its own. @param {Box} box @param {View} view @returns {{ right: number, bottom: number }} */
function reach(box, view) {
  const kids = box.props.scroll ? [] : shown(box, view).map((c) => reach(c, view));
  return { right: Math.max(box.x + box.w, ...kids.map((k) => k.right)), bottom: Math.max(box.y + box.h, ...kids.map((k) => k.bottom)) };
}

/**
 * A part of the picture: the cell, or all a scrolling box holds.
 * @typedef {{ box: Box, view: View, label?: string, left: number, width: number, height: number }} Part
 */

/** @param {Canvas} c @param {string} text @param {number} x @param {number} y @param {number} right  @param {Rect[]} taken */
function tag(c, text, x, y, right, taken) {
  const w = c.measure(text) + 2;
  const place = { x: Math.max(0, Math.min(x, right - w)), y: Math.max(0, y), w, h: TAG };
  const hits = () => taken.some((t) => place.x < t.x + t.w && t.x < place.x + place.w && place.y < t.y + t.h && t.y < place.y + place.h);
  while (hits()) {
    if (place.x >= place.w + 1) place.x -= place.w + 1;
    else place.y += place.h + 1;
  }
  taken.push(place);
  c.fill(place, "mark");
  c.text(place.x + 1, place.y - (LINE - TAG) / 2, text, "paper");
}

/**
 * Outlines each problem's boxes in one part, and writes its number beside the first. In the cell, a box scrolled out
 * of sight is marked "↓" and the number at the bottom of the box that scrolls.
 * @param {Canvas} c
 * @param {Problem[]} problems
 * @param {Part} part
 * @param {Map<Box, Box>} gone  empty for a part that shows all it holds
 * @param {Rect[]} taken
 * @param {number} right
 * @returns {number[]} the numbers marked
 */
function mark(c, problems, { box, view }, gone, taken, right) {
  const boxes = new Map(visible(box, view).map((b) => [b.path, b]));
  c.clip();
  /** @type {number[]} */
  const marked = [];
  for (const p of problems) {
    const here = p.paths.flatMap((path) => boxes.get(path) ?? []);
    if (!here.length) continue;
    marked.push(p.number);
    const seen = here.filter((b) => !gone.has(b));
    for (const b of seen) {
      const out = { x: b.x + view.dx - 1, y: b.y + view.dy - 1, w: Math.max(b.w, 1) + 2, h: Math.max(b.h, 1) + 2 };
      c.stroke(out, "mark");
    }
    if (seen.length) {
      tag(c, String(p.number), seen[0].x + seen[0].w + view.dx + 1, seen[0].y + view.dy, right, taken);
    } else {
      const holder = /** @type {Box} */ (gone.get(here[0]));
      tag(c, `↓${p.number}`, holder.x + holder.w + view.dx, holder.y + holder.h - TAG + view.dy, right, taken);
    }
  }
  return marked;
}

/** @param {Inspected} inspected @param {string} suffix @param {Map<Box, number>} tabs @returns {Promise<Picture>} */
async function draw({ cell, root, problems }, suffix, tabs) {
  const flat = { tabs, dx: MARGIN, dy: MARGIN };
  const far = reach(root, flat);
  let cut = false;
  const held = (/** @type {number} */ n) => {
    cut ||= n > LIMIT;
    return Math.min(n, LIMIT);
  };
  /** @type {Part[]} */
  const parts = [{ box: root, view: flat, left: 0, width: held(Math.max(far.right, cell.width)), height: held(Math.max(far.bottom, cell.height)) }];
  let left = parts[0].width + GAP;
  for (const box of visible(root, flat).filter(overfull)) {
    const label = `all of ${box.path}`;
    const width = held(Math.max(box.w, Math.ceil(label.length * 6.82)));
    const view = { tabs, dx: MARGIN + left - box.x, dy: MARGIN + LINE - box.y };
    // The whole of its content: the box as high as what it holds, so nothing in it is cut at its own edge.
    parts.push({ box: { ...box, h: /** @type {number} */ (box.content), content: undefined }, view, label, left, width, height: LINE + held(/** @type {number} */ (box.content)) });
    left += width + GAP;
  }
  cut ||= left - GAP > 2 * LIMIT;
  const width = Math.min(left - GAP, 2 * LIMIT);
  const height = Math.max(...parts.map((p) => p.height));
  const c = canvas(width + 2 * MARGIN, height + 2 * MARGIN);

  for (const part of parts) {
    const bottom = MARGIN + Math.min(part.height, LIMIT + (part.label ? LINE : 0));
    paint(c, part.box, part.view, { x: 0, y: 0, w: MARGIN + part.left + part.width + MARGIN, h: bottom });
  }
  c.clip();
  // The cell's edge: what is outside it does not fit.
  for (const out of [1, 2]) c.stroke({ x: MARGIN - out, y: MARGIN - out, w: cell.width + 2 * out, h: cell.height + 2 * out }, "edge", true);
  for (const { box, view, label, left: at, width: w } of parts.slice(1)) {
    c.text(MARGIN + at, MARGIN, /** @type {string} */ (label), "edge");
    const end = /** @type {Box} */ (visible(root, flat).find((b) => b.path === box.path)).h;
    // Where what shows of it ends.
    for (let x = 0; x < w; x += 6) c.fill({ x: MARGIN + at + x, y: box.y + view.dy + end, w: Math.min(3, w - x), h: 1 }, "edge");
  }

  const gone = hidden(root);
  /** @type {Rect[]} */
  const taken = [];
  const numbers = parts.flatMap((part, i) => mark(c, problems, part, i ? new Map() : gone, taken, width + 2 * MARGIN));
  if (cut) tag(c, "cut here: too long to draw", MARGIN, height + MARGIN - TAG, width + 2 * MARGIN, taken);
  const image = c.image();
  return { suffix, png: await png(image), width: image.width, height: image.height, problems: [...new Set(numbers)].sort((a, b) => a - b), cut, undrawn: [] };
}

/**
 * One picture with every tabs box on its first child, then one for each other tab, up to the limit.
 * @param {Inspected} inspected
 * @returns {Promise<Picture[]>}
 */
export async function picture(inspected) {
  const tabbed = every(inspected.root).filter((b) => b.type === "tabs");
  const parents = new Map(every(inspected.root).flatMap((b) => b.children.map((c) => /** @type {[Box, Box]} */ ([c, b]))));
  /** @type {{ suffix: string, tabs: Map<Box, number> }[]} */
  const views = [{ suffix: "", tabs: new Map() }];
  tabbed.forEach((box, t) => {
    for (let i = 1; i < box.children.length; i++) {
      /** @type {Map<Box, number>} */
      const tabs = new Map([[box, i]]);
      // The tabs boxes around it show the child that leads to it.
      for (let b = box, parent = parents.get(b); parent; b = parent, parent = parents.get(b)) if (parent.type === "tabs") tabs.set(parent, parent.children.indexOf(b));
      views.push({ suffix: `${tabbed.length > 1 ? `tabs${t + 1}-` : ""}tab${i + 1}`, tabs });
    }
  });
  // One at a time: a picture's pixels can be 100 MB, free again once it is a PNG.
  /** @type {Picture[]} */
  const out = [];
  for (const { suffix, tabs } of views.slice(0, PICTURES)) out.push(await draw(inspected, suffix, tabs));
  out[0].undrawn = views.slice(PICTURES).map((v) => v.suffix);
  return out;
}
