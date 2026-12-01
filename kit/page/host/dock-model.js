// The dock's layout as data, with no DOM (dock.js draws it): tiles that hold tabbed views, and splits of tiles in a row or
// a column. Every operation takes a layout and returns a new, normalized one; the argument is never changed. A view is
// only a string id: the model knows no workbench's vocabulary, and the caller says which ids exist (`known`).
//
// A layout is `{ root, closed }`. `closed` names the views the person closed, so that `normalize` can tell a view they
// closed from a view the layout has never heard of (a package added one): the second is opened in the first tile, the
// first stays closed.

/**
 * @typedef {{ t: "tile", id: string, views: string[], active: string | null }} Tile
 * @typedef {{ t: "split", id: string, dir: "row" | "col", kids: DockNode[], sizes: number[] }} Split
 * @typedef {Tile | Split} DockNode
 * @typedef {{ root: DockNode | null, closed: string[] }} DockLayout
 * @typedef {"center" | "left" | "right" | "top" | "bottom"} Zone
 */

/** The least share of a split a kid may be dragged down to. */
export const MIN_FRACTION = 0.06;
/** The band along each edge of a tile that splits it, as a share of the tile; the middle adds a tab. */
export const ZONE_EDGE = 0.22;
/** What `serialize` writes, and the only version `deserialize` reads. */
const VERSION = 1;
/** A stored layout nested deeper than this is read as the views it holds laid out again: it was never one a person drew. */
const MAX_DEPTH = 24;

let counter = 0;
/** @param {string} kind */
const freshId = (kind) => `${kind}${++counter}`;

/**
 * A tile, for building a layout; `normalize` repairs what is wrong with it.
 * @param {string[]} views @param {string | null} [active] @returns {Tile}
 */
export const tile = (views, active = null) => ({ t: "tile", id: freshId("t"), views: [...views], active: active ?? views[0] ?? null });

/**
 * A split, for building a layout; `sizes` are shares, which `normalize` makes sum to one.
 * @param {"row" | "col"} dir @param {DockNode[]} kids @param {number[]} sizes @returns {Split}
 */
export const split = (dir, kids, sizes) => ({ t: "split", id: freshId("s"), dir, kids, sizes });

/** @param {DockNode | null} root @param {string[]} [closed] @returns {DockLayout} */
export const layoutOf = (root, closed = []) => ({ root, closed: [...closed] });

/** @param {DockNode | null} node @returns {Tile[]} the tiles in reading order */
function tilesIn(node) {
  if (!node) return [];
  return node.t === "tile" ? [node] : node.kids.flatMap(tilesIn);
}
/** @param {DockLayout} layout */
export const tilesOf = (layout) => tilesIn(layout.root);
/** @param {DockLayout} layout @param {string} view @returns {Tile | null} */
export const tileOf = (layout, view) => tilesOf(layout).find((t) => t.views.includes(view)) ?? null;
/** @param {DockLayout} layout */
export const openViews = (layout) => tilesOf(layout).flatMap((t) => t.views);
/** @param {DockLayout} layout @param {string[]} known @returns {string[]} the known views that are not open, in `known`'s order */
export const closedViews = (layout, known) => { const open = openViews(layout); return known.filter((v) => !open.includes(v)); };

/** @param {DockNode | null} root @param {string} id @returns {DockNode | null} */
function findNode(root, id) {
  if (!root) return null;
  if (root.id === id) return root;
  if (root.t === "tile") return null;
  for (const k of root.kids) { const found = findNode(k, id); if (found) return found; }
  return null;
}

/** @param {unknown} x @returns {x is Record<string, any>} */
const isObject = (x) => typeof x === "object" && x !== null && !Array.isArray(x);

/**
 * The layout made sound: only known views, each once; no empty tile; a split of two kids or more, none of its own
 * direction (those merge, their shares multiplied); shares that are positive and sum to one; every node id unique; each
 * tile's active view one it holds. A view that is neither open nor in `closed` joins the first tile (or makes one).
 * Reads anything: what is not a node is dropped.
 * @param {unknown} layout @param {string[]} known @returns {DockLayout}
 */
export function normalize(layout, known) {
  const raw = isObject(layout) ? layout : {};
  const seenViews = new Set(), seenIds = new Set();
  /** @param {unknown} id @param {string} kind */
  const idOf = (id, kind) => {
    let out = typeof id === "string" && id !== "" && id.length <= 64 && !seenIds.has(id) ? id : freshId(kind);
    while (seenIds.has(out)) out = freshId(kind);
    seenIds.add(out);
    return out;
  };
  /** @param {unknown} x @param {number} depth @returns {DockNode | null} */
  function fix(x, depth) {
    if (!isObject(x) || depth > MAX_DEPTH) return null;
    if (x.t === "tile") {
      const views = (Array.isArray(x.views) ? x.views : []).filter((v) => typeof v === "string" && known.includes(v) && !seenViews.has(v) && seenViews.add(v));
      if (!views.length) return null;
      return { t: "tile", id: idOf(x.id, "t"), views, active: views.includes(x.active) ? x.active : views[0] };
    }
    if (x.t !== "split") return null;
    const dir = x.dir === "col" ? "col" : "row";
    const given = Array.isArray(x.kids) ? x.kids : [];
    /** @type {DockNode[]} */
    const kids = [];
    /** @type {number[]} */
    const sizes = [];
    // the split's own id is taken first, so a kid that collapses into it does not take it
    const id = idOf(x.id, "s");
    given.forEach((k, i) => {
      const f = fix(k, depth + 1);
      if (!f) return;
      const s = Array.isArray(x.sizes) ? Number(x.sizes[i]) : Number.NaN;
      const share = Number.isFinite(s) && s > 0 ? s : 1 / given.length;
      if (f.t === "split" && f.dir === dir) f.kids.forEach((kk, j) => { kids.push(kk); sizes.push(share * f.sizes[j]); });
      else { kids.push(f); sizes.push(share); }
    });
    if (kids.length === 0) return null;
    if (kids.length === 1) return kids[0];
    const total = sizes.reduce((a, b) => a + b, 0) || 1;
    return { t: "split", id, dir, kids, sizes: sizes.map((s) => s / total) };
  }
  let root = fix(raw.root, 0);
  const closed = [...new Set(Array.isArray(raw.closed) ? raw.closed : [])].filter((v) => typeof v === "string" && known.includes(v) && !seenViews.has(v));
  const fresh = known.filter((v) => !seenViews.has(v) && !closed.includes(v));
  if (fresh.length) {
    const first = tilesIn(root)[0];
    if (first) { first.views.push(...fresh); }
    else root = { t: "tile", id: idOf(null, "t"), views: fresh, active: fresh[0] };
  }
  return { root, closed };
}

/** @template T @param {T} x @returns {T} */
const clone = (x) => structuredClone(x);

/**
 * `view` out of whichever tile holds it. The tile may be left empty: `normalize` drops it.
 * @param {DockLayout} layout (a working copy) @param {string} view
 */
function takeOut(layout, view) {
  const t = tileOf(layout, view);
  if (t) {
    const i = t.views.indexOf(view);
    t.views.splice(i, 1);
    if (t.active === view) t.active = t.views[Math.min(i, t.views.length - 1)] ?? null;
  }
  layout.closed = layout.closed.filter((v) => v !== view);
}

/**
 * Puts a view in a tile, at an index (null: last), and makes it that tile's active view. A closed view opens. With no
 * tile at all (everything closed) the view makes the only tile.
 * @param {DockLayout} layout @param {string} view @param {string} tileId @param {number | null} index @param {string[]} known
 * @returns {DockLayout}
 */
export function moveView(layout, view, tileId, index, known) {
  if (!known.includes(view)) return layout;
  const r = clone(layout);
  if (!r.root) return normalize({ root: tile([view]), closed: r.closed.filter((v) => v !== view) }, known);
  const dst = findNode(r.root, tileId);
  if (!dst || dst.t !== "tile") return layout;
  const at = (/** @type {number} */ n) => Math.max(0, Math.min(Number.isFinite(index ?? Number.NaN) ? Math.trunc(/** @type {number} */ (index)) : n, n));
  if (dst.views.includes(view)) {
    const i = dst.views.indexOf(view);
    dst.views.splice(i, 1);
    const j = index === null || !Number.isFinite(index) ? dst.views.length : index > i ? index - 1 : index;
    dst.views.splice(Math.max(0, Math.min(Math.trunc(j), dst.views.length)), 0, view);
  } else {
    takeOut(r, view);
    dst.views.splice(index === null ? dst.views.length : at(dst.views.length), 0, view);
  }
  dst.active = view;
  return normalize(r, known);
}

/**
 * A view in a tile of its own beside `tileId`, on a side of it: half the room of the tile it splits. A view alone in
 * the tile it is dropped on does not move.
 * @param {DockLayout} layout @param {string} view @param {string} tileId @param {"left" | "right" | "top" | "bottom"} side @param {string[]} known
 * @returns {DockLayout}
 */
export function splitWith(layout, view, tileId, side, known) {
  if (!known.includes(view)) return layout;
  const r = clone(layout);
  const dst = findNode(r.root, tileId);
  if (!dst || dst.t !== "tile") return layout;
  if (dst.views.length === 1 && dst.views[0] === view) return layout;
  takeOut(r, view);
  const made = tile([view]);
  const before = side === "left" || side === "top";
  const old = { ...dst };
  const both = split(side === "left" || side === "right" ? "row" : "col", before ? [made, old] : [old, made], [0.5, 0.5]);
  for (const k of Object.keys(dst)) delete (/** @type {any} */ (dst))[k];
  Object.assign(dst, both);
  return normalize(r, known);
}

/** @param {DockLayout} layout @param {string} view @param {string[]} known @returns {DockLayout} */
export function closeView(layout, view, known) {
  if (!known.includes(view) || !tileOf(layout, view)) return layout;
  const r = clone(layout);
  takeOut(r, view);
  r.closed.push(view);
  return normalize(r, known);
}

/** @param {DockLayout} layout @param {string[]} known @returns {{ id: string, open: boolean }[]} every known view, in `known`'s order, and whether it is open */
export function viewChoices(layout, known) {
  const open = openViews(layout);
  return known.map((id) => ({ id, open: open.includes(id) }));
}

/**
 * What a choice in the views menu does: an open view closes, a closed one opens in `tileId` (null: the first tile, or a
 * tile of its own when none is open). An unknown view changes nothing.
 * @param {DockLayout} layout @param {string} view @param {string | null} tileId @param {string[]} known @returns {DockLayout}
 */
export function toggleView(layout, view, tileId, known) {
  if (!known.includes(view)) return layout;
  if (tileOf(layout, view)) return closeView(layout, view, known);
  return moveView(layout, view, tileId ?? tilesOf(layout)[0]?.id ?? "", null, known);
}

/** @param {DockLayout} layout @param {string} tileId @param {string} view @returns {DockLayout} */
export function activate(layout, tileId, view) {
  const t = tilesOf(layout).find((x) => x.id === tileId);
  if (!t || !t.views.includes(view) || t.active === view) return layout;
  const r = clone(layout);
  const target = tilesOf(r).find((x) => x.id === tileId);
  if (target) target.active = view;
  return r;
}

/**
 * The gutter after kid `i` of a split moved: kid `i` is `size`, and kid `i + 1` gives or takes the difference, so no
 * other kid changes. Neither goes under MIN_FRACTION. A size that is not a number moves nothing.
 * @param {DockLayout} layout @param {string} splitId @param {number} i @param {number} size @returns {DockLayout}
 */
export function resize(layout, splitId, i, size) {
  const node = findNode(layout.root, splitId);
  if (!node || node.t !== "split" || !Number.isInteger(i) || i < 0 || i >= node.kids.length - 1 || !Number.isFinite(size)) return layout;
  const pair = node.sizes[i] + node.sizes[i + 1];
  if (pair < 2 * MIN_FRACTION) return layout;
  const a = Math.max(MIN_FRACTION, Math.min(pair - MIN_FRACTION, size));
  const r = clone(layout);
  const target = findNode(r.root, splitId);
  if (target?.t === "split") { target.sizes[i] = a; target.sizes[i + 1] = pair - a; }
  return r;
}

/**
 * Which part of a tile a point drops on, from where it is in the tile's body as shares (0 to 1) across and down: an
 * edge band splits on that side (the nearest edge, in a corner), the middle adds a tab.
 * @param {number} fx @param {number} fy @returns {Zone}
 */
export function zoneOf(fx, fy) {
  const d = Math.min(fx, 1 - fx, fy, 1 - fy);
  if (!Number.isFinite(d) || d >= ZONE_EDGE) return "center";
  return d === fx ? "left" : d === 1 - fx ? "right" : d === fy ? "top" : "bottom";
}

/** @param {DockLayout} layout @returns {string} */
export const serialize = (layout) => JSON.stringify({ v: VERSION, root: layout.root, closed: layout.closed });

/**
 * A stored layout read back, normalized to the views that exist now. Anything that is not a layout this version wrote
 * (not JSON, another version, a root that holds no view) gives `fallback`, or with none, every view in one tile.
 * @param {unknown} text @param {string[]} known @param {DockLayout | null} fallback @returns {DockLayout}
 */
export function deserialize(text, known, fallback) {
  const again = () => normalize(fallback ?? layoutOf(known.length ? tile(known) : null), known);
  if (typeof text !== "string") return again();
  /** @type {unknown} */
  let data;
  try { data = JSON.parse(text); } catch { return again(); }
  if (!isObject(data) || data.v !== VERSION || !("root" in data)) return again();
  if (data.root !== null && !isObject(data.root)) return again();
  // with every view called closed, normalize adds none: what is left of the root is all it held
  if (data.root !== null && normalize({ root: data.root, closed: known }, known).root === null) return again();
  return normalize(data, known);
}
