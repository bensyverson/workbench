// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// An anchored edge (README, "Edges"): an `.edge` whose offset the kit computes from the two frames' extents for the
// built records. `anchor` is "min", "center" or "max" for every axis, an array of one per axis, or a pair
// { from, to }; `offset` is then a nudge. The result is a plain { scale, offset }: every check, path and conversion
// downstream is an ordinary edge's. The composed record keeps each edge as written, and as computed, in `frames`. The
// edge is shown on a point that crosses a wire between two boxes' pixels (the boxes fixture: a panel's mark on a page).
import { test, after } from "node:test";
import assert from "node:assert/strict";
import { boxes } from "../../define/fixtures/boxes-dialect.js";
import { maze, GRID } from "../../define/fixtures/seams-dialects.js";
import { composedOf } from "../index.js";
import { check, codes, errors, spokenInItsOwnWords, workbench } from "./helpers.js";

/**
 * A box `big` of 192 by 128 pixels and a box `hud` of `w` by `h` to place on it, the hud's mark wired to big's focus.
 * `edge` is the hud's edge onto big; `noExtent` deletes the hud's px extent.
 * @param {unknown} edge @param {{ w?: number, h?: number, noExtent?: boolean }} [o]
 */
function onBig(edge, o = {}) {
  const big = boxes()("big").size({ width: 192, height: 128 });
  const hg = boxes((d) => { d.name = "hudboxes"; if (o.noExtent) delete d.frames.px.extent; });
  const hud = hg("hud").size({ width: o.w ?? 160, height: o.h ?? 24 });
  return workbench("anchor-test").part(big).part(hud).edge(hud.frame.px, big.frame.px, edge).wire(hud.out.mark, big.in.focus).show(big);
}

/** The hud's conversion into big's px, as the composed record plans it. */
const placed = (w) => {
  const x = composedOf(w.build()).composed.wires.find((y) => y.from === "hud.out.mark");
  return { scale: x.convert[0].scale, offset: x.convert[0].offset };
};
const failed = (w) => errors(check(w));

test("anchor ['center', 'min'] with an offset nudge centers the panel along the top, 4 pixels down: the kit computes [16, 4]", () => {
  const w = onBig({ scale: 1, anchor: ["center", "min"], offset: [0, 4] });
  assert.deepEqual(failed(w), []);
  assert.deepEqual(placed(w), { scale: [1, 1], offset: [16, 4] });
});

test("one anchor for every axis: 'max' puts the panel in the bottom-right corner (y grows downward, so max is the bottom)", () => {
  assert.deepEqual(placed(onBig({ scale: 1, anchor: "max" })), { scale: [1, 1], offset: [32, 104] });
});

test("a negative inset at a max side and a positive one at a min side move the picture inward", () => {
  assert.deepEqual(placed(onBig({ scale: 1, anchor: ["max", "min"], offset: [-10, 10] }, { w: 90, h: 40 })), { scale: [1, 1], offset: [92, 10] });
});

test("the pair form puts the first frame's `from` point on the second's `to` point: a label under the box, touching it", () => {
  const w = onBig({ scale: 1, anchor: { from: ["center", "min"], to: ["center", "max"] } }, { w: 80, h: 14 });
  assert.deepEqual(failed(w), []);
  assert.deepEqual(placed(w), { scale: [1, 1], offset: [56, 128] });
});

test("in a pair, each side is one anchor for every axis or an array of one per axis", () => {
  assert.deepEqual(placed(onBig({ scale: 1, anchor: { from: "center", to: ["center", "max"] } }, { w: 80, h: 14 })), { scale: [1, 1], offset: [56, 121] });
});

test("the alignment is computed on the scaled box: a half-size picture centered, and a flipped one still lands inside", () => {
  assert.deepEqual(placed(onBig({ scale: 0.5, anchor: "center" })), { scale: [0.5, 0.5], offset: [56, 58] });
  // x flipped: the scaled box is [-160, 0], so its low end at big's low end is an offset of 160, spanning 0..160
  assert.deepEqual(placed(onBig({ scale: [-1, 1], anchor: "min" })), { scale: [-1, 1], offset: [160, 0] });
});

test("the composed record keeps each edge in `frames`, as written (normalized per axis) and as computed", () => {
  const record = composedOf(onBig({ scale: 1, anchor: ["center", "min"], offset: [0, 4] }).build()).composed;
  assert.equal(record.frames.length, 1);
  const [f] = record.frames;
  assert.equal(f.from, "hud.px");
  assert.equal(f.to, "big.px");
  assert.equal(typeof f.line, "number");
  assert.deepEqual(f.given, { scale: [1, 1], offset: [0, 4], anchor: { from: ["center", "min"], to: ["center", "min"] } });
  assert.deepEqual(f.edge, { scale: [1, 1], offset: [16, 4] });
  const frames = (edge) => composedOf(onBig(edge).build()).composed.frames;
  assert.deepEqual(frames("fit").map((x) => x.given), ["fit"]);
  assert.deepEqual(frames({ scale: 1, offset: [16, 4] }).map((x) => [x.given, x.edge]), [[{ scale: [1, 1], offset: [16, 4] }, { scale: [1, 1], offset: [16, 4] }]]);
});

test("the plan prints the computed edge, then where it came from: the anchors, the nudge and the two boxes", () => {
  const plan = (w) => composedOf(w.build()).plan;
  const line = plan(onBig({ scale: 1, anchor: ["center", "min"], offset: [0, 4] })).find((l) => l.startsWith("hud.out.mark")) ?? "";
  assert.match(line, /^hud\.out\.mark → big\.in\.focus: \(value\): hudboxes\.px → boxes\.px, point, ×1 \+\[16, 4\] \(anchored at line \d+: \[center, min\] \+\[0, 4\], \[0, 0\]\.\.\[160, 24\] in \[0, 0\]\.\.\[192, 128\]\)$/);
  const pair = plan(onBig({ scale: 1, anchor: { from: ["center", "min"], to: ["center", "max"] } }, { w: 80, h: 14 })).join("\n");
  assert.match(pair, /\(anchored at line \d+: \[center, min\] on \[center, max\] \+\[0, 0\], \[0, 0\]\.\.\[80, 14\] in \[0, 0\]\.\.\[192, 128\]\)/);
  assert.match(plan(onBig("fit")).join("\n"), /\(fit at line \d+: \[0, 0\]\.\.\[160, 24\] in \[0, 0\]\.\.\[192, 128\]\)/);
  assert.doesNotMatch(plan(onBig({ scale: 1, offset: [16, 4] })).join("\n"), /anchored|fit at/, "an ordinary edge adds nothing");
});

test("an anchored edge with a frame that declares no extent is S256, naming the frame and offering an ordinary edge", () => {
  const ds = check(onBig({ scale: 1, anchor: "min" }, { noExtent: true }));
  assert.deepEqual(codes(errors(ds)), ["S256"]);
  assert.match(ds[0].message, /hudboxes\.px declares no extent/);
  assert.match(ds[0].message, /anchored edge/);
  assert.match(ds[0].tip, /\.edge\(hud\.frame\.px, big\.frame\.px, \{ scale: …, offset: … \}\)/);
  // the same frames with an ordinary edge still build
  assert.deepEqual(failed(onBig({ scale: 1, offset: 0 }, { noExtent: true })), []);
});

test("an anchor that is no anchor: a word or a key the shape refuses is B004, an array of the wrong length S257", () => {
  for (const anchor of ["top", ["min", "middle"], { from: "min" }, { to: "max" }, { from: "min", to: "max", by: "min" }, 3, null]) {
    assert.deepEqual(codes(failed(onBig({ scale: 1, anchor }))), ["B004"], JSON.stringify(anchor));
  }
  const short = failed(onBig({ scale: 1, anchor: ["min"] }));
  assert.deepEqual(codes(short), ["S257"]);
  assert.match(short[0].message, /anchor/);
});

test("an edge key the kit does not know is B004 at the edge", () => {
  const ds = failed(onBig({ scale: 1, rotate: 90 }));
  assert.deepEqual(codes(ds), ["B004"]);
  assert.match(`${ds[0].message} ${ds[0].tip}`, /rotate/);
});

test("an S257 edge's fix offers each form for the frames at hand, with placeholders and no canned numbers", () => {
  const ds = failed(onBig({ scale: 0 }));
  assert.deepEqual(codes(ds), ["S257"]);
  assert.doesNotMatch(ds[0].tip, /32|16/);
  assert.match(ds[0].tip, /\.edge\(hud\.frame\.px, big\.frame\.px, \{ scale: <n>, anchor: <anchor> \}\)/);
  assert.match(ds[0].tip, /\.edge\(hud\.frame\.px, big\.frame\.px, \{ scale: <n>, offset: \[<x>, <y>\] \}\)/);
});

test("an anchored edge is compared by its computed numbers: a second path that agrees is fine, one that disagrees is S253 and prints the derivation", () => {
  const big = boxes()("big").size({ width: 192, height: 128 });
  const hg = boxes((d) => { d.name = "hudboxes"; });
  const hud = hg("hud").size({ width: 160, height: 24 });
  const both = (name, offset) => workbench(name).part(big).part(hud).edge(hud.frame.px, big.frame.px, { scale: 1, anchor: ["center", "min"] }).edge(big.frame.px, hud.frame.px, { scale: 1, offset }).wire(hud.out.mark, big.in.focus).show(big);
  assert.deepEqual(failed(both("a", [-16, 0])), []);
  const ds = failed(both("b", 0));
  assert.deepEqual(codes(ds), ["S253"]);
  assert.match(ds[0].message, /\(anchored at line \d+: \[center, min\] \+\[0, 0\], \[0, 0\]\.\.\[160, 24\] in \[0, 0\]\.\.\[192, 128\]\)/);
});

test("S251 on a point onto a frame whose extent is known on both sides names the frames and offers fit beside an edge", () => {
  const big = boxes()("big").size({ width: 192, height: 128 });
  const hud = boxes((d) => { d.name = "hudboxes"; })("hud").size({ width: 160, height: 24 });
  const ds = failed(workbench("c").part(big).part(hud).wire(hud.out.mark, big.in.focus).show(big));
  assert.deepEqual(codes(ds), ["S251"]);
  assert.match(ds[0].message, /hudboxes\.px/);
  assert.match(ds[0].tip, /\.edge\(hud\.frame\.px, big\.frame\.px, "fit"\)/);
  assert.match(ds[0].tip, /\.edge\(hud\.frame\.px, big\.frame\.px, \{ scale: …, offset: … \}\)/);
  // and on an Event whose record holds a point
  const level = maze()("level").grid(GRID).control("(pl, pad) => { pl.dx = pad.left ? -1 : 0; }");
  const wired = failed(workbench("d").part(level).part(big).wire(level.out.picked, big.in.ping).show(big));
  assert.deepEqual(codes(wired), ["S251"]);
  assert.match(wired[0].tip, /\.edge\(level\.frame\.cell, big\.frame\.px, "fit"\)/);
});

after(spokenInItsOwnWords);
