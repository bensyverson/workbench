// Questions asked of a solved tree: which siblings differ only in data, and what is below what scrolling shows.

/** @import { Box } from "./panel.js" */

/** How many siblings of one shape it takes before only the first prints: a few buttons stay readable. */
const COLLAPSE = 4;
/** Props that hold a box's data rather than its look. */
export const DATA = ["key", "value", "min", "max", "step"];
/** Props that change how a box looks and not where it goes, so not what is wrong with it. */
export const LOOKS = ["color", "background", "tone", "bold", "line", "disabled"];

/**
 * Numbers each box by its shape, which is the box apart from its data and its place: what two siblings must share to
 * print as one. A shape names its children by their numbers, not their text, which would double at every level.
 * @param {string[]} ignore  props that are not part of a shape
 * @returns {(box: Box) => number}
 */
export function shapes(ignore) {
  /** @type {Map<string, number>} */
  const numbers = new Map();
  /** @type {Map<Box, number>} */
  const known = new Map();
  /** @param {Box} box @returns {number} */
  const of = (box) => {
    let number = known.get(box);
    if (number !== undefined) return number;
    const props = Object.entries(box.props).filter(([name]) => !ignore.includes(name))
      .map(([name, value]) => [name, name === "send" ? Object.keys(value).sort() : value])
      .sort(([a], [b]) => String(a).localeCompare(String(b)));
    const key = JSON.stringify([box.type, box.col, props, box.children.map(of)]);
    number = numbers.get(key) ?? numbers.size;
    numbers.set(key, number);
    known.set(box, number);
    return number;
  };
  return of;
}

/**
 * A box's children of one shape, where there are enough to collapse them; tabs keep every child.
 * @param {Box} box
 * @param {(box: Box) => number} [shape]  one `shapes` for the whole tree, so each box is numbered once
 * @param {number} [least]  how many make a kind
 * @returns {Map<Box, Box[]>} each such child with all of its kind
 */
export function repeats(box, shape = shapes(DATA), least = COLLAPSE) {
  /** @type {Map<number, Box[]>} */
  const alike = new Map();
  if (box.type !== "tabs") {
    for (const c of box.children) {
      // A cell's column is its shape's: cells of one row are never repeats of each other.
      const key = shape(c);
      alike.set(key, [...(alike.get(key) ?? []), c]);
    }
  }
  /** @type {Map<Box, Box[]>} */
  const of = new Map();
  for (const members of alike.values()) if (members.length >= least) for (const m of members) of.set(m, members);
  return of;
}

/**
 * Each box's path with every repeated sibling read as the first.
 * @param {Box} root
 * @param {string[]} [ignore]
 * @param {number} [least]
 * @returns {Map<Box, string>}
 */
export function canonical(root, ignore = DATA, least) {
  const shape = shapes(ignore);
  /** @type {Map<Box, string>} */
  const paths = new Map([[root, root.path]]);
  const walk = (/** @type {Box} */ box) => {
    const same = repeats(box, shape, least);
    for (const c of box.children) {
      const first = same.get(c)?.[0] ?? c;
      paths.set(c, `${paths.get(box)}${first.path.slice(box.path.length)}`);
      walk(c);
    }
  };
  walk(root);
  return paths;
}

/**
 * The boxes wholly below the bottom of a box that scrolls, each with the scrolling box that hides it. A header row
 * stays at the top, so neither it nor its cells are among them.
 * @param {Box} root
 * @returns {Map<Box, Box>}
 */
export function hidden(root) {
  /** @type {Map<Box, Box>} */
  const out = new Map();
  const walk = (/** @type {Box} */ box, /** @type {Box | undefined} */ scroller) => {
    if (box.props.header) return;
    if (scroller && box.y >= scroller.y + scroller.h) out.set(box, scroller);
    const tighter = box.props.scroll && (!scroller || box.y + box.h < scroller.y + scroller.h) ? box : scroller;
    for (const c of box.children) walk(c, tighter);
  };
  walk(root, undefined);
  return out;
}

/** @param {Box} root @returns {Box[]} every box, the outer first */
export const every = (root) => [root, ...root.children.flatMap(every)];
