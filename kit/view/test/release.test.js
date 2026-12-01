// @ts-nocheck: a stand-in page, which TypeScript cannot follow here.
// Whether a drag's release is outside its view (which cancels it), and the slider's half of that cancel.
import { test } from "node:test";
import assert from "node:assert/strict";
import { releasedOutside, createSliderDrag } from "../release.js";
import { AREA_ATTR } from "../tag.js";

const rect = (left, top, width, height) => ({ left, top, width, height, right: left + width, bottom: top + height });

/** A view in `ancestors` (nearest first, each `{ box, overflow? }`), in a window of 800 by 600. */
function mount(box, ancestors = [], more = {}) {
  const doc = {
    documentElement: { clientWidth: 800, clientHeight: 600 },
    body: {},
    defaultView: { getComputedStyle: (el) => ({ overflowX: el.overflow ?? "visible", overflowY: el.overflow ?? "visible" }) },
  };
  let parent = doc.body;
  for (const a of [...ancestors].reverse()) parent = { parentElement: parent, overflow: a.overflow, getBoundingClientRect: () => a.box, hasAttribute: (name) => !!a.area && name === AREA_ATTR };
  return { ownerDocument: doc, parentElement: parent, getBoundingClientRect: () => box, offsetWidth: box.width, offsetHeight: box.height, scrollWidth: box.width, scrollHeight: box.height, querySelectorAll: () => [], ...more };
}

test("a view with no frame holds what its elements draw outside it: floats and positioned content give it no height", () => {
  const view = mount(rect(100, 100, 400, 0), [], { offsetHeight: 0, scrollHeight: 0 });
  const child = (box, parentElement = view, overflow) => ({ parentElement, overflow, getBoundingClientRect: () => box });
  const card = child(rect(100, 100, 80, 60));
  const scroller = child(rect(300, 100, 100, 100), view, "auto");
  // its content runs far past what the scroller shows of it, and a hidden element has no box
  const long = child(rect(300, 100, 100, 400), scroller);
  const none = child(rect(0, 0, 0, 0));
  view.querySelectorAll = () => [card, scroller, long, none];
  assert.deepEqual([[110, 110], [250, 190], [399, 199]].map(([x, y]) => out(view, x, y, true)), [false, false, false]);
  assert.deepEqual([[350, 250], [150, 250], [50, 50]].map(([x, y]) => out(view, x, y, true)), [true, true, true]);
  // a framed view is its element's box alone
  assert.equal(out(view, 110, 110, false), true);
});
const from = { x: 150, y: 150 };
const out = (view, x, y, overflow) => releasedOutside(view, from, { x, y }, overflow);

test("a release past an edge of the view's box is outside, and one in it is not", () => {
  const view = mount(rect(100, 100, 200, 100));
  assert.deepEqual([[100, 100], [299, 199]].map(([x, y]) => out(view, x, y)), [false, false]);
  assert.deepEqual([[99, 150], [300, 150], [150, 99], [150, 200], [-5, 150]].map(([x, y]) => out(view, x, y)), [true, true, true, true, true]);
});

test("what a scrolling or clipping ancestor cuts off is outside: a tall view in a cell, a view of a stack", () => {
  // the view is 100..900 down, its cell shows 100..300 of it; the cell around that clips nothing
  const view = mount(rect(100, 100, 200, 800), [{ box: rect(100, 100, 200, 800) }, { box: rect(100, 100, 200, 200), overflow: "auto" }]);
  assert.equal(out(view, 150, 299), false);
  assert.equal(out(view, 150, 350), true);
  // a stacked layer larger than its stack's box, which hides the rest
  const layer = mount(rect(50, 50, 400, 400), [{ box: rect(100, 100, 200, 200), overflow: "hidden" }]);
  assert.deepEqual([out(layer, 200, 200), out(layer, 60, 200)], [false, true]);
});

test("a release past the window's edge is outside, whatever the view's box says", () => {
  const view = mount(rect(100, 100, 900, 900));
  assert.deepEqual([out(view, 799, 599), out(view, 800, 150), out(view, 150, 600)], [false, true, true]);
});

test("a view with no frame holds what overflows its element, at the element's scale; a framed one does not", () => {
  // laid out 200 wide and 500 of content, drawn at half size
  const view = mount(rect(100, 100, 100, 50), [], { offsetWidth: 200, offsetHeight: 100, scrollWidth: 500, scrollHeight: 100 });
  assert.equal(out(view, 340, 120, true), false);
  assert.equal(out(view, 360, 120, true), true);
  assert.equal(out(view, 340, 120, false), true);
});

test("a stacked layer's release anywhere in the whole stack is inside, and past the stack is outside", () => {
  // a small layer (170 by 85) in a stack of 560 by 280 that hides what overflows it, in a cell wider than the stack
  const stack = { box: rect(100, 100, 560, 280), overflow: "hidden", area: true };
  const view = mount(rect(300, 200, 170, 85), [{ box: rect(300, 200, 170, 85) }, stack, { box: rect(0, 0, 800, 600), overflow: "auto" }]);
  const at = (x, y) => releasedOutside(view, { x: 350, y: 220 }, { x, y });
  assert.deepEqual([at(110, 110), at(659, 379), at(400, 150)], [false, false, false]);
  assert.deepEqual([at(90, 200), at(670, 200), at(400, 390)], [true, true, true]);
});

test("a view with no frame holds its whole cell: below short content is inside, past the cell is outside", () => {
  // the content is 60 high in a slot (the area) that is the cell's whole 400 by 500
  const slot = { box: rect(100, 50, 400, 500), area: true };
  const cell = { box: rect(100, 50, 400, 500), overflow: "auto" };
  const view = mount(rect(100, 50, 400, 60), [slot, cell]);
  assert.deepEqual([[150, 80], [150, 549], [499, 300]].map(([x, y]) => out(view, x, y, true)), [false, false, false]);
  assert.deepEqual([[99, 300], [500, 300], [150, 550]].map(([x, y]) => out(view, x, y, true)), [true, true, true]);
  // a panel passes no overflow, and holds its cell the same way
  assert.equal(out(view, 150, 500, false), false);
});

test("what content draws past the cell, and a scrolling element around the cell cuts off, is still decided by what shows", () => {
  // content 900 high in a 200-high slot of a cell that scrolls: below the cell is outside
  const view = mount(rect(100, 100, 200, 900), [{ box: rect(100, 100, 200, 200), area: true }, { box: rect(100, 100, 200, 200), overflow: "auto" }]);
  assert.deepEqual([out(view, 150, 299, true), out(view, 150, 350, true)], [false, true]);
  // a cell partly past what an outer scroller shows holds only the part that shows
  const cut = mount(rect(100, 100, 200, 50), [{ box: rect(100, 100, 200, 400), area: true }, { box: rect(100, 100, 200, 250), overflow: "auto" }]);
  assert.deepEqual([out(cut, 150, 340, true), out(cut, 150, 360, true)], [false, true]);
});

test("a release within a click's travel of the press is never outside: a handle that overhangs its view still clicks", () => {
  const view = mount(rect(100, 100, 200, 100));
  const at = { x: 97, y: 150 };
  assert.equal(releasedOutside(view, at, { x: 99, y: 151 }), false);
  assert.equal(releasedOutside(view, at, { x: 90, y: 150 }), true);
});

function sliders(outside = (_from, to) => to.x > 100) {
  const later = [];
  const drag = createSliderDrag({ outside, later: (fn) => later.push(fn) });
  const el = { localName: "input", type: "range", value: "2" };
  const ev = (x, pointerId = 1, button = 0) => ({ pointerId, button, clientX: x, clientY: 0 });
  return { drag, el, ev, tick: () => later.splice(0).forEach((fn) => fn()) };
}

test("a slider released outside goes back to its value at the press, and the gesture's later events are dropped", () => {
  const { drag, el, ev, tick } = sliders();
  drag.down(el, ev(10));
  el.value = "7";
  assert.equal(drag.drops(el), false);
  assert.equal(drag.up(ev(500)), el);
  assert.equal(el.value, "2");
  // a browser may set the value from the release point after pointerup, and then says input and change
  assert.deepEqual([drag.drops(el), drag.drops(el), drag.drops({})], [true, true, false]);
  tick();
  assert.equal(drag.drops(el), false);
});

test("a slider released inside, one that sent nothing, another pointer, a cancelled one and another input are left alone", () => {
  const { drag, el, ev } = sliders();
  const moved = () => { drag.drops(el); el.value = "7"; };
  drag.down(el, ev(10)); moved();
  assert.equal(drag.up(ev(50)), null);
  drag.down(el, ev(10));
  assert.equal(drag.up(ev(500)), null);
  drag.down(el, ev(10)); moved();
  assert.equal(drag.up(ev(500, 2)), null);
  drag.cancel();
  assert.equal(drag.up(ev(500)), null);
  drag.down(el, ev(10, 1, 2)); moved();
  assert.equal(drag.up(ev(500)), null);
  const text = { localName: "input", type: "text", value: "a" };
  drag.down(text, ev(10)); drag.drops(text);
  assert.equal(drag.up(ev(500)), null);
  assert.equal(el.value, "7");
});

test("a held slider is lost to its own kind of pointer only: another type's press, release or cancel leaves it held", () => {
  const { drag, el, ev } = sliders();
  const touch = (x, pointerId = 5) => ({ ...ev(x, pointerId), pointerType: "touch" });
  const mouse = (x) => ({ ...ev(x, 1), pointerType: "mouse" });
  const moved = () => { drag.drops(el); el.value = "7"; };
  drag.down(el, touch(10)); moved();
  drag.again(mouse(0));
  drag.down(el, mouse(0));
  drag.down({}, mouse(0));
  drag.cancel(mouse(0));
  assert.deepEqual([drag.heldByOther(mouse(0)), drag.heldByOther(touch(0, 6)), drag.heldByOther(touch(0))], [true, true, false]);
  assert.equal(drag.up(touch(500)), el);
  assert.equal(el.value, "2");
  assert.equal(drag.heldByOther(mouse(0)), false);
  // a new primary touch says the first one's release was lost, and its own cancel ends it
  for (const lose of [() => drag.again(touch(0, 6)), () => drag.cancel(touch(0))]) {
    drag.down(el, touch(10)); moved();
    lose();
    assert.equal(drag.up(touch(500)), null);
  }
});

test("a new press forgets a dropped gesture", () => {
  const { drag, el, ev } = sliders();
  drag.down(el, ev(10)); drag.drops(el); drag.up(ev(500));
  drag.down(el, ev(10));
  assert.equal(drag.drops(el), false);
});
