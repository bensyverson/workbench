// @ts-nocheck: layouts are built by hand and read back through their fields, which the checker cannot follow here.
// The dock's layout model (dock-model.js): pure data in, pure data out. Every operation returns a new layout, leaves its
// argument alone, and returns a normalized one.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  tile, split, layoutOf, tilesOf, tileOf, openViews, closedViews, normalize, moveView, splitWith, closeView, activate, viewChoices, toggleView,
  resize, serialize, deserialize, MIN_FRACTION, ZONE_EDGE, zoneOf,
} from "../dock-model.js";

const KNOWN = ["a", "b", "c", "d"];
const row = (...kids) => split("row", kids, kids.map(() => 1 / kids.length));
const sizesSum = (n) => n.sizes.reduce((x, y) => x + y, 0);
const names = (l) => tilesOf(l).map((t) => t.views.join("+"));

/** Every invariant normalize promises, checked over a whole layout. */
function sound(l, known = KNOWN) {
  const seenViews = new Set(), seenIds = new Set();
  const walk = (n) => {
    assert.ok(!seenIds.has(n.id), `id ${n.id} is unique`);
    seenIds.add(n.id);
    if (n.t === "tile") {
      assert.ok(n.views.length > 0, "no empty tile");
      assert.ok(n.views.includes(n.active), "active is in the tile");
      for (const v of n.views) { assert.ok(known.includes(v), `${v} is known`); assert.ok(!seenViews.has(v), `${v} once`); seenViews.add(v); }
    } else {
      assert.ok(n.kids.length >= 2, "a split has two kids or more");
      assert.equal(n.sizes.length, n.kids.length);
      assert.ok(Math.abs(sizesSum(n) - 1) < 1e-9, "sizes sum to one");
      assert.ok(n.sizes.every((s) => s > 0));
      for (const k of n.kids) { assert.ok(!(k.t === "split" && k.dir === n.dir), "no same-direction nesting"); walk(k); }
    }
  };
  if (l.root) walk(l.root);
  for (const c of l.closed) { assert.ok(known.includes(c)); assert.ok(!seenViews.has(c), `${c} closed and open`); }
  for (const k of known) assert.ok(seenViews.has(k) || l.closed.includes(k), `${k} is open or closed`);
}

test("normalize collapses a split with one child, and drops an empty tile", () => {
  const l = normalize(layoutOf(split("row", [tile(["a", "b"]), tile([])], [0.5, 0.5])), ["a", "b"]);
  assert.equal(l.root.t, "tile");
  assert.deepEqual(l.root.views, ["a", "b"]);
  sound(l, ["a", "b"]);
});

test("normalize drops unknown and repeated views, and fixes a bad active", () => {
  const l = normalize(layoutOf(tile(["a", "x", "a", "b"], "x")), ["a", "b"]);
  assert.deepEqual(l.root.views, ["a", "b"]);
  assert.equal(l.root.active, "a");
  sound(l, ["a", "b"]);
});

test("normalize appends views the layout has neither open nor closed, to the first tile", () => {
  const l = normalize(layoutOf(row(tile(["a"]), tile(["b"])), []), KNOWN);
  assert.deepEqual(names(l), ["a+c+d", "b"]);
  sound(l);
});

test("normalize leaves a closed view closed, and drops a closed one that is unknown or open", () => {
  const l = normalize(layoutOf(tile(["a", "b", "c"]), ["d", "x", "a"]), KNOWN);
  assert.deepEqual(l.closed, ["d"]);
  assert.deepEqual(openViews(l), ["a", "b", "c"]);
});

test("normalize with nothing open and every view closed gives no root", () => {
  const l = normalize(layoutOf(null, KNOWN), KNOWN);
  assert.equal(l.root, null);
  assert.deepEqual(l.closed, KNOWN);
});

test("normalize merges a split nested in a split of its direction, multiplying the sizes", () => {
  const inner = split("row", [tile(["b"]), tile(["c"])], [0.5, 0.5]);
  const l = normalize(layoutOf(split("row", [tile(["a"]), inner], [0.5, 0.5]), ["d"]), KNOWN);
  assert.equal(l.root.kids.length, 3);
  assert.deepEqual(l.root.sizes.map((s) => Math.round(s * 100)), [50, 25, 25]);
  sound(l);
});

test("normalize repairs sizes: missing, non-positive, not summing to one", () => {
  const l = normalize(layoutOf(split("col", [tile(["a"]), tile(["b"]), tile(["c"])], [3, -1, NaN]), ["d"]), KNOWN);
  sound(l);
  assert.ok(l.root.sizes[0] > l.root.sizes[1]);
});

test("normalize gives a repeated node id a fresh one, and a node with no id one", () => {
  const t1 = { t: "tile", id: "same", views: ["a"], active: "a" }, t2 = { t: "tile", id: "same", views: ["b"], active: "b" };
  const l = normalize({ root: { t: "split", dir: "row", kids: [t1, t2], sizes: [1, 1] }, closed: ["c", "d"] }, KNOWN);
  sound(l);
});

test("normalize does not change its argument, and is idempotent", () => {
  const raw = layoutOf(split("row", [tile(["a", "q"]), tile([])], [1, 1]), []);
  const copy = structuredClone(raw);
  const once = normalize(raw, KNOWN);
  assert.deepEqual(raw, copy);
  assert.deepEqual(normalize(once, KNOWN), once);
});

test("moveView to another tile at an index; the emptied tile goes and the split collapses", () => {
  const l = normalize(layoutOf(row(tile(["a"]), tile(["b", "c"])), ["d"]), KNOWN);
  const [t1, t2] = tilesOf(l);
  const m = moveView(l, "a", t2.id, 1, KNOWN);
  assert.deepEqual(names(m), ["b+a+c"]);
  assert.equal(m.root.t, "tile");
  assert.equal(m.root.active, "a");
  sound(m);
  assert.equal(tilesOf(l).length, 2, "the argument is unchanged");
  assert.ok(t1.id);
});

test("moveView within a tile reorders: an index after the view's own place counts the view gone", () => {
  const l = layoutOf(tile(["a", "b", "c"]), ["d"]);
  const id = l.root.id;
  assert.deepEqual(moveView(l, "a", id, 3, KNOWN).root.views, ["b", "c", "a"]);
  assert.deepEqual(moveView(l, "c", id, 0, KNOWN).root.views, ["c", "a", "b"]);
  assert.deepEqual(moveView(l, "b", id, 2, KNOWN).root.views, ["a", "b", "c"]);
  assert.deepEqual(moveView(l, "a", id, null, KNOWN).root.views, ["b", "c", "a"]);
});

test("moveView clamps an index out of range", () => {
  const l = layoutOf(row(tile(["a"]), tile(["b"])), ["c", "d"]);
  const [, t2] = tilesOf(l);
  assert.deepEqual(moveView(l, "a", t2.id, 99, KNOWN).root.views, ["b", "a"]);
  assert.deepEqual(moveView(l, "a", t2.id, -5, KNOWN).root.views, ["a", "b"]);
});

test("moveView opens a closed view in a tile, and from none opens the first tile", () => {
  const l = normalize(layoutOf(tile(["a"]), ["b", "c", "d"]), KNOWN);
  const m = moveView(l, "c", l.root.id, null, KNOWN);
  assert.deepEqual(m.root.views, ["a", "c"]);
  assert.deepEqual(m.closed, ["b", "d"]);
  const none = normalize(layoutOf(null, KNOWN), KNOWN);
  const o = moveView(none, "b", "nowhere", null, KNOWN);
  assert.deepEqual(names(o), ["b"]);
  assert.deepEqual(o.closed, ["a", "c", "d"]);
});

test("moveView to a tile that is not there, or of a view that is not known, changes nothing", () => {
  const l = normalize(layoutOf(row(tile(["a"]), tile(["b"])), ["c", "d"]), KNOWN);
  assert.deepEqual(moveView(l, "a", "nowhere", 0, KNOWN), l);
  assert.deepEqual(moveView(l, "zzz", tilesOf(l)[0].id, 0, KNOWN), l);
});

test("splitWith: each side makes a split, new tile on that side, half and half", () => {
  const l = normalize(layoutOf(tile(["a", "b"]), ["c", "d"]), KNOWN);
  for (const [side, dir, first] of [["left", "row", true], ["right", "row", false], ["top", "col", true], ["bottom", "col", false]]) {
    const s = splitWith(l, "b", l.root.id, side, KNOWN);
    assert.equal(s.root.t, "split");
    assert.equal(s.root.dir, dir);
    assert.deepEqual(s.root.sizes, [0.5, 0.5]);
    assert.deepEqual(names(s), first ? ["b", "a"] : ["a", "b"]);
    sound(s);
  }
});

test("splitWith a view from another tile takes it out of that tile, and a tile it empties goes", () => {
  const l = normalize(layoutOf(row(tile(["a"]), tile(["b", "c"])), ["d"]), KNOWN);
  const [t1, t2] = tilesOf(l);
  const s = splitWith(l, "a", t2.id, "bottom", KNOWN);
  assert.equal(s.root.dir, "col");
  assert.deepEqual(names(s), ["b+c", "a"]);
  assert.ok(!tilesOf(s).some((t) => t.id === t1.id));
  sound(s);
});

test("splitWith a view alone in the tile it is dropped on changes nothing", () => {
  const l = normalize(layoutOf(row(tile(["a"]), tile(["b"])), ["c", "d"]), KNOWN);
  const [t1] = tilesOf(l);
  assert.deepEqual(splitWith(l, "a", t1.id, "left", KNOWN), l);
});

test("splitWith a view out of its own tile that holds others splits that tile", () => {
  const l = normalize(layoutOf(tile(["a", "b", "c"]), ["d"]), KNOWN);
  const s = splitWith(l, "c", l.root.id, "right", KNOWN);
  assert.deepEqual(names(s), ["a+b", "c"]);
  sound(s);
});

test("splitWith a closed view opens it in the new tile", () => {
  const l = normalize(layoutOf(tile(["a", "b"]), ["c", "d"]), KNOWN);
  const s = splitWith(l, "d", l.root.id, "left", KNOWN);
  assert.deepEqual(names(s), ["d", "a+b"]);
  assert.deepEqual(s.closed, ["c"]);
});

test("splitting a tile of a same-direction split joins that split, three ways", () => {
  const l = normalize(layoutOf(row(tile(["a"]), tile(["b", "c"])), ["d"]), KNOWN);
  const [, t2] = tilesOf(l);
  const s = splitWith(l, "c", t2.id, "right", KNOWN);
  assert.equal(s.root.kids.length, 3);
  assert.ok(Math.abs(sizesSum(s.root) - 1) < 1e-9);
  sound(s);
});

test("closeView: the view is closed, the tile's active moves on, an emptied tile goes", () => {
  const l = normalize(layoutOf(row(tile(["a"]), tile(["b", "c"], "b")), ["d"]), KNOWN);
  const c1 = closeView(l, "b", KNOWN);
  assert.deepEqual(names(c1), ["a", "c"]);
  assert.equal(tilesOf(c1)[1].active, "c");
  assert.deepEqual(c1.closed.sort(), ["b", "d"]);
  const c2 = closeView(c1, "a", KNOWN);
  assert.equal(c2.root.t, "tile");
  assert.deepEqual(c2.root.views, ["c"]);
  sound(c2);
});

test("closeView of the last view leaves no root, every view closed", () => {
  let l = normalize(layoutOf(tile(["a", "b"]), ["c", "d"]), KNOWN);
  l = closeView(closeView(l, "a", KNOWN), "b", KNOWN);
  assert.equal(l.root, null);
  assert.deepEqual([...l.closed].sort(), KNOWN);
  assert.deepEqual(closedViews(l, KNOWN).sort(), KNOWN);
});

test("closeView of a view that is closed or unknown changes nothing", () => {
  const l = normalize(layoutOf(tile(["a", "b"]), ["c", "d"]), KNOWN);
  assert.deepEqual(closeView(l, "c", KNOWN), l);
  assert.deepEqual(closeView(l, "zzz", KNOWN), l);
});

test("activate sets a tile's active view; one that is not in it, or a tile that is not there, changes nothing", () => {
  const l = normalize(layoutOf(tile(["a", "b"], "a"), ["c", "d"]), KNOWN);
  assert.equal(activate(l, l.root.id, "b").root.active, "b");
  assert.deepEqual(activate(l, l.root.id, "c"), l);
  assert.deepEqual(activate(l, "nowhere", "b"), l);
});

test("resize sets one kid's size, the next gives or takes the difference", () => {
  const l = normalize(layoutOf(row(tile(["a"]), tile(["b"]), tile(["c"])), ["d"]), KNOWN);
  const r = resize(l, l.root.id, 0, 0.5);
  assert.ok(Math.abs(r.root.sizes[0] - 0.5) < 1e-9);
  assert.ok(Math.abs(r.root.sizes[1] - (2 / 3 - 0.5)) < 1e-9 || r.root.sizes[1] >= MIN_FRACTION);
  assert.ok(Math.abs(sizesSum(r.root) - 1) < 1e-9);
  assert.ok(Math.abs(r.root.sizes[2] - 1 / 3) < 1e-9, "the third kid is not touched");
});

test("resize clamps both sides to the minimum fraction", () => {
  const l = normalize(layoutOf(row(tile(["a"]), tile(["b"])), ["c", "d"]), KNOWN);
  const lo = resize(l, l.root.id, 0, -3);
  assert.equal(lo.root.sizes[0], MIN_FRACTION);
  assert.ok(Math.abs(lo.root.sizes[1] - (1 - MIN_FRACTION)) < 1e-9);
  const hi = resize(l, l.root.id, 0, 9);
  assert.ok(Math.abs(hi.root.sizes[1] - MIN_FRACTION) < 1e-9);
  assert.equal(resize(l, l.root.id, 0, NaN).root.sizes[0], 0.5);
});

test("resize of a split that is not there, or a gutter that is not, changes nothing", () => {
  const l = normalize(layoutOf(row(tile(["a"]), tile(["b"])), ["c", "d"]), KNOWN);
  assert.deepEqual(resize(l, "nowhere", 0, 0.3), l);
  assert.deepEqual(resize(l, l.root.id, 5, 0.3), l);
  assert.deepEqual(resize(l, tilesOf(l)[0].id, 0, 0.3), l);
});

test("operations do not change their argument", () => {
  const l = normalize(layoutOf(row(tile(["a"]), tile(["b", "c"])), ["d"]), KNOWN);
  const copy = structuredClone(l);
  const [, t2] = tilesOf(l);
  moveView(l, "a", t2.id, 0, KNOWN);
  splitWith(l, "c", t2.id, "top", KNOWN);
  closeView(l, "b", KNOWN);
  activate(l, t2.id, "c");
  resize(l, l.root.id, 0, 0.3);
  assert.deepEqual(l, copy);
});

test("tileOf finds the tile holding a view, and null for a closed one", () => {
  const l = normalize(layoutOf(row(tile(["a"]), tile(["b"])), ["c", "d"]), KNOWN);
  assert.equal(tileOf(l, "b").views[0], "b");
  assert.equal(tileOf(l, "c"), null);
});

test("zoneOf: the middle is a tab, an edge band of 22% splits, the nearest edge wins", () => {
  assert.equal(ZONE_EDGE, 0.22);
  assert.equal(zoneOf(0.5, 0.5), "center");
  assert.equal(zoneOf(0.1, 0.5), "left");
  assert.equal(zoneOf(0.9, 0.5), "right");
  assert.equal(zoneOf(0.5, 0.05), "top");
  assert.equal(zoneOf(0.5, 0.95), "bottom");
  assert.equal(zoneOf(0.05, 0.1), "left", "a corner goes to the nearer edge");
  assert.equal(zoneOf(0.1, 0.05), "top");
  assert.equal(zoneOf(0.23, 0.5), "center");
  assert.equal(zoneOf(Number.NaN, 0.5), "center");
});

test("serialize and deserialize round-trip a layout", () => {
  const l = normalize(layoutOf(row(tile(["a"]), split("col", [tile(["b", "c"], "c"), tile(["d"])], [0.3, 0.7])), []), KNOWN);
  assert.deepEqual(deserialize(serialize(l), KNOWN, null), l);
  assert.equal(typeof serialize(l), "string");
});

test("deserialize tolerates garbage: it returns the fallback, normalized, or the views as they come", () => {
  const fallback = layoutOf(row(tile(["a", "b"]), tile(["c", "d"])), []);
  for (const bad of [null, undefined, "", "not json", "{", "[]", "42", "null", '"x"', '{"v":1}', '{"v":1,"root":5}', '{"v":99,"root":{"t":"tile","views":["a"]}}', '{"v":1,"root":{"t":"split"}}', "[1,2]"]) {
    const l = deserialize(bad, KNOWN, fallback);
    sound(l);
    assert.deepEqual(names(l), ["a+b", "c+d"], `fallback for ${bad}`);
  }
  const none = deserialize("garbage", KNOWN, null);
  sound(none);
  assert.deepEqual(none.root.views, KNOWN, "no fallback: one tile of every view");
});

test("deserialize of a layout that holds unknown views and misses new ones repairs it", () => {
  const text = JSON.stringify({ v: 1, root: { t: "tile", id: "t1", views: ["a", "gone"], active: "gone" }, closed: ["b"] });
  const l = deserialize(text, KNOWN, null);
  sound(l);
  assert.deepEqual(l.root.views, ["a", "c", "d"]);
  assert.deepEqual(l.closed, ["b"]);
});

test("deserialize reads hostile shapes without throwing", () => {
  const nasty = [
    { v: 1, root: { t: "tile", views: "abc" } },
    { v: 1, root: { t: "tile", views: [1, null, {}, "a"] }, closed: "b" },
    { v: 1, root: { t: "split", dir: "diagonal", kids: [{ t: "tile", views: ["a"] }, null, 7], sizes: "x" } },
    { v: 1, root: { t: "split", kids: { length: 1e9 } } },
    { v: 1, root: { t: "tile", views: ["__proto__", "constructor", "a"] } },
  ];
  for (const x of nasty) sound(deserialize(JSON.stringify(x), KNOWN, null));
});

test("a deeply nested stored layout does not overflow the stack", () => {
  let node = { t: "tile", views: ["a"] };
  for (let i = 0; i < 5000; i += 1) node = { t: "split", dir: i % 2 ? "row" : "col", kids: [node, { t: "tile", views: ["b"] }], sizes: [1, 1] };
  const l = deserialize(JSON.stringify({ v: 1, root: node }), KNOWN, null);
  sound(l);
});

test("viewChoices: every known view in order, each with whether it is open, so a menu can check the open ones", () => {
  const l = normalize(layoutOf(row(tile(["c"]), tile(["a"])), ["b", "d"]), KNOWN);
  assert.deepEqual(viewChoices(l, KNOWN), [{ id: "a", open: true }, { id: "b", open: false }, { id: "c", open: true }, { id: "d", open: false }]);
  assert.deepEqual(viewChoices(layoutOf(null, KNOWN), KNOWN).map((c) => c.open), [false, false, false, false]);
});

test("toggleView: a closed view opens in the tile asked for, an open one closes, an unknown one changes nothing", () => {
  const l = normalize(layoutOf(row(tile(["a"]), tile(["b"])), ["c", "d"]), KNOWN);
  const opened = toggleView(l, "c", tilesOf(l)[1].id, KNOWN);
  assert.deepEqual(names(opened), ["a", "b+c"]);
  assert.equal(tileOf(opened, "c").active, "c");
  const closed = toggleView(opened, "b", tilesOf(opened)[0].id, KNOWN);
  assert.deepEqual(names(closed), ["a", "c"]);
  assert.ok(closed.closed.includes("b"));
  assert.equal(toggleView(l, "zzz", tilesOf(l)[0].id, KNOWN), l);
  sound(opened);
  sound(closed);
});

test("toggleView with every view closed opens the view alone, and with a null tile in the first tile", () => {
  const empty = layoutOf(null, KNOWN);
  assert.deepEqual(names(toggleView(empty, "b", null, KNOWN)), ["b"]);
  const l = normalize(layoutOf(row(tile(["a"]), tile(["b"])), ["c", "d"]), KNOWN);
  assert.deepEqual(names(toggleView(l, "c", null, KNOWN)), ["a+c", "b"]);
});
