// For one fault of one box, the changes worth trying: each is data (what to set, where) and the words for it.
// fixes.js solves with a change and offers it only if that adds no new fault.

import { LINE, textWidth } from "./measure.js";
import { BUTTON, TAB, heightOf, max, oneLine, pads, stripWidth, weight, widthOf } from "./layout.js";
import { MIN_BAR, px } from "./problems.js";

/** @import { Size } from "./panel.js" */
/** @import { Work } from "./layout.js" */
/** @import { Found } from "./problems.js" */

/**
 * One change to a tree, at a path.
 * @typedef {{ path: string, set?: Record<string, unknown>, column?: [number, Size], remove?: true, wrap?: true }} Edit
 * `id` says what kind of change it is, so that repeats of a fault can take the same one. `keep` is a box that must
 * still be this high afterwards: a box that scrolls in a sliver is no fix.
 * @typedef {{ id: string, text: string, edits: Edit[], keep?: { path: string, h: number } }} Candidate
 */

const up = (/** @type {number} */ n) => Math.ceil(n - 1e-6);
const down = (/** @type {number} */ n) => Math.floor(n + 1e-6);

/** @param {Work} box @returns {Work[]} the boxes around it, the outer one first */
const above = (box) => (box.parent ? [...above(box.parent), box.parent] : []);

/** The boxes around one that need telling to take their height from outside. @param {Work} box */
const fitHigh = (box) => above(box).filter((b) => !b.defH && !weight(heightOf(b.node)) && b.node.type !== "grid" && b.node.type !== "gridRow");

const named = (/** @type {Work[]} */ boxes) => boxes.map((b) => b.path).join(", ");
const widest = (/** @type {Work[]} */ boxes) => [...boxes].sort((a, b) => b.w - a.w);
const gridOf = (/** @type {Work} */ box) => (box.parent?.node.type === "gridRow" ? /** @type {Work} */ (box.parent.parent) : null);
const numericWidth = (/** @type {Work} */ box) => (typeof box.node.props.width === "number" ? box.node.props.width : null);

/** Lowering something else that has a width in pixels, to make `excess` px of room. @param {Work} box @param {number} excess @returns {Candidate[]} */
function narrowOthers(box, excess) {
  const grid = gridOf(box);
  if (grid) {
    return (grid.node.props.columns ?? []).flatMap((size, i) =>
      i !== box.col && typeof size === "number" && size > excess
        ? [{ id: `lower-column${i}`, text: `lower columns[${i}] of ${grid.path} from ${size} to ${down(size - excess)}`, edits: [{ path: grid.path, column: /** @type {[number, Size]} */ ([i, down(size - excess)]) }] }]
        : []);
  }
  if (box.parent?.node.type !== "row") return [];
  const { children } = box.parent;
  return widest(children.filter((c) => c !== box && (numericWidth(c) ?? 0) > excess)).map((c) => {
    const to = down(/** @type {number} */ (numericWidth(c)) - excess);
    return { id: `lower-sibling${children.indexOf(c)}`, text: `lower ${c.path} width from ${numericWidth(c)} to ${to}`, edits: [{ path: c.path, set: { width: to } }] };
  });
}

/** Ways to give a box `need` px of width, which is `excess` more than it has. @param {Work} box @param {number} need @param {number} excess @returns {Candidate[]} */
function widen(box, need, excess) {
  const { path, node } = box;
  const grid = gridOf(box);
  /** @type {Candidate[]} */
  const out = [];
  /** @type {Candidate | null} */
  let own = null;
  if (typeof node.props.width === "number") {
    own = { id: "own", text: `raise ${path} width to ${need}`, edits: [{ path, set: { width: need } }] };
    if (grid && grid.columns[box.col] < need) {
      own = { id: "own-column", text: `${own.text} and widen columns[${box.col}] of ${grid.path} to ${need}`, edits: [...own.edits, { path: grid.path, column: [box.col, need] }] };
    }
  } else if (grid) {
    const size = grid.node.props.columns?.[box.col];
    const text = typeof size === "number" ? `widen columns[${box.col}] of ${grid.path} to ${need}` : `make columns[${box.col}] of ${grid.path} ${need} wide`;
    own = { id: "column", text, edits: [{ path: grid.path, column: [box.col, need] }] };
  } else if (node.type === "slider" || node.type === "meter") {
    own = { id: "own", text: `set ${path} width to ${need}`, edits: [{ path, set: { width: need } }] };
  }
  const others = narrowOthers(box, excess);
  if (own) out.push(own);
  const limit = above(box).reverse().find((b) => typeof b.node.props.width === "number");
  if (limit && !grid) {
    const from = /** @type {number} */ (limit.node.props.width);
    out.push({ id: "limit", text: `widen ${limit.path} from ${from} to ${up(from + excess)}`, edits: [{ path: limit.path, set: { width: up(from + excess) } }] });
  }
  for (const other of others) {
    out.push(own ? { id: `own+${other.id}`, text: `${own.text} and ${other.text}`, edits: [...own.edits, ...other.edits] } : other);
  }
  return out;
}

/** @param {Found} found @param {number} need @param {number} excess @returns {Candidate[]} */
function clipped(found, need, excess) {
  const { box } = found;
  const { path, node, parent } = box;
  const out = widen(box, up(need), excess);
  if (node.type === "text") {
    const fill = parent?.node.type === "row" && node.props.width === undefined;
    const text = fill ? `give ${path} width: "fill" and wrap: true` : `set wrap: true on ${path}`;
    out.push({ id: "wrap", text, edits: [{ path, set: fill ? { wrap: true, width: "fill" } : { wrap: true } }] });
  }
  return out;
}

/** A cell of a grid wider than its column: narrow the cell, or widen the column. @param {Work} box @param {number} column @param {number} excess @returns {Candidate[]} */
function pastColumn(box, column, excess) {
  const grid = /** @type {Work} */ (gridOf(box));
  const need = up(column + excess);
  const widened = { id: "column", text: `widen columns[${box.col}] of ${grid.path} to ${need}`, edits: [{ path: grid.path, column: /** @type {[number, Size]} */ ([box.col, need]) }] };
  return [
    { id: "own", text: `lower ${box.path} width to ${down(column)}`, edits: [{ path: box.path, set: { width: down(column) } }] },
    widened,
    ...narrowOthers(box, excess).map((other) => ({ id: `column+${other.id}`, text: `${widened.text} and ${other.text}`, edits: [...widened.edits, ...other.edits] })),
  ];
}

/** @param {Found} found @param {number} need @param {number} excess @returns {Candidate[]} */
function wide(found, need, excess) {
  const { box, cell, column } = found;
  const { node, path, children } = box;
  if (column !== undefined) return pastColumn(box, column, excess);
  if (node.type === "text" || node.type === "button") return widen(box, up(need), excess);
  /** @type {Candidate[]} */
  const out = [];
  /** @param {string} id @param {string} text @param {Edit[]} edits */
  const add = (id, text, edits) => out.push({ id, text, edits });
  const lower = (/** @type {Work} */ c) => {
    const from = /** @type {number} */ (numericWidth(c));
    add(`lower-child${children.indexOf(c)}`, `lower ${c.path} width from ${from} to ${down(from - excess)}`, [{ path: c.path, set: { width: down(from - excess) } }]);
  };
  if (cell) {
    if (typeof node.props.width === "number") add("cell", `lower ${path} width to ${down(node.props.width - excess)} or less`, [{ path, set: { width: down(node.props.width - excess) } }]);
    return out;
  }
  if (node.type === "grid") {
    const sizes = node.props.columns ?? [];
    const columns = box.columns.map((w, i) => ({ w, i })).filter((c) => c.w > excess).sort((a, b) => b.w - a.w);
    for (const { w, i } of columns) {
      if (typeof sizes[i] === "number") add(`lower-column${i}`, `lower columns[${i}] of ${path} from ${px(w)} to ${down(w - excess)}`, [{ path, column: [i, down(w - excess)] }]);
    }
    for (const { i } of columns) {
      if (sizes[i] !== "fit") continue;
      const texts = children.flatMap((row) => row.children).filter((c) => c.col === i && c.node.type === "text");
      add(`fill-column${i}`, `make columns[${i}] of ${path} "fill" in place of "fit"`, [{ path, column: [i, "fill"] }]);
      add(`cut-column${i}`, `make columns[${i}] of ${path} "fill" in place of "fit", and give its texts maxLines: 1 if a cut is meant`,
        [{ path, column: [i, "fill"] }, ...texts.map((t) => ({ path: t.path, set: { maxLines: 1 } }))]);
    }
  }
  if (node.type === "row") {
    for (const c of widest(children.filter((child) => child.node.type === "text" && widthOf(child.node) === "fit" && child.w > excess))) {
      const at = children.indexOf(c);
      add(`wrap-child${at}`, `give ${c.path} width: "fill" so it takes only what is left, with wrap: true`, [{ path: c.path, set: { width: "fill", wrap: true } }]);
      add(`cut-child${at}`, `give ${c.path} width: "fill" so it takes only what is left, with maxLines: 1 if a cut is meant`, [{ path: c.path, set: { width: "fill", maxLines: 1 } }]);
    }
  }
  widest(children.filter((c) => (numericWidth(c) ?? 0) > excess)).forEach(lower);
  if (typeof node.props.width === "number") add("own", `raise ${path} width from ${node.props.width} to ${up(node.props.width + excess)}`, [{ path, set: { width: up(node.props.width + excess) } }]);
  const gap = node.props.gap ?? 0;
  if (node.type === "row" && gap > 0 && children.length > 1) {
    const to = Math.max(0, down(gap - excess / (children.length - 1)));
    add("gap", `lower ${path} gap from ${gap} to ${to}`, [{ path, set: { gap: to } }]);
  }
  const pad = pads(node);
  if (pad.x > 0) {
    const to = Math.max(0, down(pad.x - excess / 2));
    add("pad", `lower ${path} pad at the sides to ${to}`, [{ path, set: { pad: [pad.y, to] } }]);
  }
  if (node.type === "tabs" && stripWidth(node) > box.w && max(children.map((child) => child.w)) <= box.w) {
    const longest = max((node.props.labels ?? []).map((l) => textWidth(l) + 2 * TAB.padX));
    add("labels", `shorten the labels of ${path}, the longest is ${longest} px with its sides`, []);
  }
  return out;
}

/** The change that lets `target` take what is left and scroll, with every box around it that must say so. @param {Work} target @param {Work} from @returns {Candidate | null} */
function scrolling(target, from) {
  const { node, path } = target;
  if (node.type !== "col" && node.type !== "row") return null;
  const size = heightOf(node);
  const scroll = !node.props.scroll;
  const fill = !weight(size);
  const outer = fitHigh(target);
  /** @type {Edit[]} */
  const edits = outer.map((b) => ({ path: b.path, set: { height: "fill" } }));
  if (scroll || fill) edits.push({ path, set: { scroll: true, ...(fill ? { height: "fill" } : {}) } });
  const own = [scroll ? "scroll: true" : null, !fill ? null : typeof size === "number" ? `height: "fill" in place of ${size}` : 'height: "fill"'].filter(Boolean);
  const steps = own.length ? [`give ${path} ${own.join(" and ")}`] : [];
  if (outer.length) steps.push(`${steps.length ? "also " : ""}give ${named(outer)} height: "fill"`);
  if (!steps.length) return null;
  return { id: `scroll${path.slice(from.path.length)}`, text: steps.join("; "), edits, keep: { path, h: 2 * LINE } };
}

/** Putting a grid, which cannot scroll, in a box that does. @param {Work} grid @param {Work} from @returns {Candidate} */
function wrapped(grid, from) {
  const outer = fitHigh(grid);
  return {
    id: `wrap-grid${grid.path.slice(from.path.length)}`,
    text: `put ${grid.path} inside ui.col({ height: "fill", scroll: true }, <that grid>)${outer.length ? `; also give ${named(outer)} height: "fill"` : ""}`,
    edits: [...outer.map((b) => ({ path: b.path, set: { height: "fill" } })), { path: grid.path, wrap: /** @type {true} */ (true) }],
  };
}

/** Content `excess` px taller than its box: the box lowest down the tallest path that can scroll comes first. @param {Found} found @param {number} excess @returns {Candidate[]} */
function tall(found, excess) {
  const { box, need } = found;
  const { node, path } = box;
  /** @type {Work[]} */
  const stacks = [];
  /** @type {Work | null} */
  let grid = null;
  for (let at = /** @type {Work | undefined} */ (box); at; at = [...at.children].sort((a, b) => b.h - a.h)[0]) {
    if (at.node.type === "grid") {
      grid = at.h > excess ? at : null;
      break;
    }
    if (((at.node.type === "col" && at.children.length > 1) || at.node.props.scroll) && at.h > excess) stacks.unshift(at);
  }
  /** @type {(Candidate | null)[]} */
  const out = stacks.map((at) => scrolling(at, box));
  if (grid) {
    const holder = grid.parent;
    out.push(holder?.node.type === "col" && holder.children.length === 1 ? scrolling(holder, box) : wrapped(grid, box));
  }
  out.push(scrolling(box, box));
  const height = node.props.height;
  if (node.type === "text") {
    out.push({ id: "own", text: `remove ${path} height`, edits: [{ path, set: { height: undefined } }] });
  } else if (typeof height === "number") {
    out.push({ id: "own", text: `raise ${path} height from ${height} to ${up(need)}`, edits: [{ path, set: { height: up(need) } }] });
  }
  const gap = node.props.gap ?? 0;
  if (node.type === "col" && gap > 0 && box.children.length > 1) {
    const to = Math.max(0, down(gap - excess / (box.children.length - 1)));
    out.push({ id: "gap", text: `lower ${path} gap from ${gap} to ${to}`, edits: [{ path, set: { gap: to } }] });
  }
  const pad = pads(node);
  if (pad.y > 0) {
    const to = Math.max(0, down(pad.y - excess / 2));
    out.push({ id: "pad", text: `lower ${path} pad at top and bottom to ${to}`, edits: [{ path, set: { pad: [to, pad.x] } }] });
  }
  return out.filter((c) => c !== null);
}

/** A space that sends and has no area: it was written to be pressed, so it is given room, never left out. @param {Work} box @returns {Candidate[]} */
function pressRoom(box) {
  const { path, w, h } = box;
  return /** @type {const} */ (["fill", BUTTON.height]).map((width) => {
    const set = { ...(w <= 0 ? { width } : {}), ...(h <= 0 ? { height: LINE } : {}) };
    const words = Object.entries(set).map(([name, value]) => `${name}: ${JSON.stringify(value)}`);
    return { id: `room-${width}`, text: `give ${path} ${words.join(" and ")}`, edits: [{ path, set }] };
  });
}

/** A box with no width or no height. @param {Found} found @returns {Candidate[]} */
function empty(found) {
  const { node, path, parent, w, defW, defH } = found.box;
  const dim = w <= 0 ? "width" : "height";
  const size = dim === "width" ? widthOf(node) : heightOf(node);
  const definite = (/** @type {Work} */ b) => (dim === "width" ? b.defW : b.defH);
  /** @type {Candidate[]} */
  const out = [];
  if (weight(size) && parent && !definite(parent)) {
    const outer = above(found.box).filter((b) => !definite(b) && b.node.type !== "grid" && b.node.type !== "gridRow");
    if (outer.length && !(dim === "width" ? defW : defH)) {
      out.push({ id: "fill", text: `${dim} "fill" has nothing to share here: give ${named(outer)} ${dim}: "fill"`, edits: outer.map((b) => ({ path: b.path, set: { [dim]: "fill" } })) });
    }
  }
  if (node.type === "space") out.push(...pressRoom(found.box));
  else if (parent && parent.node.type !== "tabs" && (node.type === "text" ? !oneLine(node.text) : !found.box.children.length)) {
    const text = node.type === "text" && !node.text ? `leave ${path} out when its string is empty: <condition> ? <node> : null` : `leave ${path} out: <condition> ? <node> : null`;
    out.push({ id: "remove", text, edits: [{ path, remove: true }] });
  }
  return out;
}

/** A box too low: one that scrolls and shows less than a line, or a bar. @param {Work} box @param {number} need @returns {Candidate[]} */
function sliver(box, need) {
  const { path, node } = box;
  const { height } = node.props;
  const edits = [{ path, set: { height: up(need) } }];
  if (typeof height === "number") return [{ id: "own", text: `raise ${path} height from ${height} to ${up(need)}`, edits }];
  return node.type === "meter" || node.type === "slider" ? [{ id: "own", text: `set ${path} height to ${up(need)}`, edits }] : [];
}

/**
 * The changes worth trying for one fault, best first. `need` and `excess` are those of the worst of its repeats.
 * @param {Found} found
 * @param {number} need
 * @param {number} excess
 * @returns {Candidate[]}
 */
export function candidates(found, need, excess) {
  switch (found.kind) {
    case "clipped": return clipped(found, need, excess);
    case "squeezed": return found.axis === "high" ? sliver(found.box, need) : widen(found.box, MIN_BAR, excess);
    case "overflow": return found.axis === "wide" ? wide(found, need, excess) : tall({ ...found, need }, excess);
    case "empty": return empty(found);
    case "unmeasured": return [];
  }
}
