// The layout of views as CSS, the parts with no DOM (leaf WWgEfw): a framed view's slot is sized by the host from its
// frame's extent, and a split's cells share the split's whole box in either direction.
import { test } from "node:test";
import assert from "node:assert/strict";
import { frameSlotStyle, splitCellStyle, placedGenerated, flipVars } from "../view-layout.js";

test("the generated views a layout places, so the page can put away the headings they left behind", () => {
  const view = { kind: "view", part: "p", view: "v", label: "V" };
  assert.deepEqual(placedGenerated(null), []);
  assert.deepEqual(placedGenerated(view), []);
  assert.deepEqual(placedGenerated({ kind: "split", direction: "row", fractions: [1, 1], items: [{ kind: "stack", items: [view, view] }, { kind: "split", direction: "column", fractions: [1, 1], items: [view, { kind: "tabs", items: [{ kind: "generated", name: "controls" }, { kind: "generated", name: "editor" }] }] }] }), ["controls", "editor"]);
});

test("a framed view's slot is its frame's extent, as large as fits its cell", () => {
  // a wide cross-section: the whole width, or the whole height where the cell is the wider
  assert.deepEqual(frameSlotStyle({ min: [0, 0], max: [1000, 560] }), { aspectRatio: "1000 / 560", width: "min(100cqw, calc(100cqh * 1.785714))" });
  // an extent that does not start at zero is its size; a tall page is the cell's height at most
  assert.deepEqual(frameSlotStyle({ min: [-18, -12], max: [18, 12] }), { aspectRatio: "36 / 24", width: "min(100cqw, calc(100cqh * 1.5))" });
  assert.deepEqual(frameSlotStyle({ min: [0, 0], max: [612, 792] }), { aspectRatio: "612 / 792", width: "min(100cqw, calc(100cqh * 0.772727))" });
});

test("a view with no frame, or a frame with no box, is not sized by the host: its slot is its cell", () => {
  assert.equal(frameSlotStyle(null), null);
  assert.equal(frameSlotStyle(undefined), null);
  assert.equal(frameSlotStyle({ min: [0, 0], max: [0, 560] }), null, "no width");
  assert.equal(frameSlotStyle({ min: [0, 10], max: [100, 10] }), null, "no height");
  assert.equal(frameSlotStyle({ min: [0, 0], max: [Infinity, 10] }), null);
  assert.equal(frameSlotStyle({ min: [0, 0], max: [NaN, 10] }), null);
  assert.equal(frameSlotStyle({ min: [0], max: [100] }), null, "a 1-D frame has no box");
  // an extent written max first still has a box
  assert.deepEqual(frameSlotStyle({ min: [100, 50], max: [0, 0] }), { aspectRatio: "100 / 50", width: "min(100cqw, calc(100cqh * 2))" });
});

test("a split's cells share its whole box by their fractions, a column's height as a row's width", () => {
  // the Lens leg's split("column", [4, 1], <view>, "controls"): four fifths and one fifth, basis 0, so a cell's
  // share never depends on what it holds
  assert.deepEqual(splitCellStyle([4, 1], 0), { flex: "0.8 1 0%" });
  assert.deepEqual(splitCellStyle([4, 1], 1), { flex: "0.2 1 0%" });
  assert.deepEqual(splitCellStyle([0.7, 0.3], 0), { flex: "0.7 1 0%" });
  // fractions that sum to less than one still fill the box (a flex container hands out only that share of its room)
  assert.deepEqual(splitCellStyle([0.4, 0.4], 0), { flex: "0.5 1 0%" });
  assert.deepEqual(splitCellStyle([1, 1, 1], 2), { flex: "0.333333 1 0%" });
});

test("a framed view that asks for its cell's width takes it whole, and its cell scrolls what is taller (fit: \"width\")", () => {
  // leaf X7ckxu: Page Layout's tall page, 612 by 792 units, in a wide cell; the default is unchanged
  // (review EPJBZJ) the width is the box's own, 100%, not the container's 100cqw: where scrollbars take room (not an
  // overlay: Windows, a Mac with a mouse), 100cqw is wider than what the vertical scrollbar leaves, and the page then
  // scrolled sideways too, its right edge under the scrollbar (seen in WebKit on a 200 by 600 frame)
  assert.deepEqual(frameSlotStyle({ min: [0, 0], max: [612, 792] }, "width"), { aspectRatio: "612 / 792", width: "100%" });
  assert.deepEqual(frameSlotStyle({ min: [0, 0], max: [612, 792] }, undefined), { aspectRatio: "612 / 792", width: "min(100cqw, calc(100cqh * 0.772727))" });
  assert.equal(frameSlotStyle(null, "width"), null);
});

test("a stacked view is told which axes its frame edge mirrors, so what must read upright can be flipped back", () => {
  assert.deepEqual(flipVars({ flip: [true, false] }), { "--wb-flip-x": "-1", "--wb-flip-y": "1" });
  assert.deepEqual(flipVars({ flip: [false, true] }), { "--wb-flip-x": "1", "--wb-flip-y": "-1" });
});
