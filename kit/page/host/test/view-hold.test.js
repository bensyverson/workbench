// @ts-nocheck: a stand-in DOM and loaded workbenches, which TypeScript cannot follow here.
// While a pointer is held on a view, the views keep the geometry the pointer went down on (leaf E5wVtF): a Grip that
// changes its frame's extent made the host re-fit the view under a still pointer, so the value chased itself. The
// workbench is the render fixture (pins and tag: a board, a stack, a panel, neither a founding example) with an extent
// planted that grows as a pin moves right, as a page grows with its size or a lens bench with its lens.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench } from "../../../core/load.js";
import { createSession } from "../session.js";
import { renderDiagnostics } from "../view-check.js";
import { frames } from "../../fixtures/bench.js";
import { AREA_ATTR } from "../../../view/tag.js";
import { plant, RENDER_FIXTURE } from "../fixtures/render-fixture.js";
import { HELD_ATTR } from "../view-hold.js";

class FakeNode {
  constructor(tag) {
    this.tag = tag; this.attrs = {}; this.children = []; this.parentNode = null; this.listeners = {}; this.classList = { toggle() {} };
    this.style = { setProperty(k, v) { this[k] = v; } };
  }
  setAttribute(k, v) { this.attrs[k] = v; }
  removeAttribute(k) { delete this.attrs[k]; }
  append(...c) { for (const x of c) { this.children.push(x); if (x instanceof FakeNode) x.parentNode = this; } }
  replaceChildren() { for (const c of this.children) if (c instanceof FakeNode) c.parentNode = null; this.children = []; }
  addEventListener(type, fn) { (this.listeners[type] ??= []).push(fn); }
  emit(type, ev = {}) { for (const fn of [...(this.listeners[type] ?? [])]) fn(ev); }
}
class FakeDocument extends FakeNode {
  constructor() { super("#document"); }
  removeEventListener(type, fn) { this.listeners[type] = (this.listeners[type] ?? []).filter((x) => x !== fn); }
}
globalThis.Node = FakeNode;
globalThis.document = { createElement: (tag) => new FakeNode(tag), createTextNode: (text) => Object.assign(new FakeNode("#text"), { text }) };
globalThis.customElements = { get: () => true };
/** The display frames asked for outside the run's own. */
const painted = [];
globalThis.requestAnimationFrame = (fn) => { painted.push(fn); return painted.length; };
const { createViewStage } = await import("../view-stage.js");

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
  renderCheck: renderDiagnostics,
};
const dir = (p) => fileURLToPath(new URL(`../../../../${RENDER_FIXTURE.dir}/${p}`, import.meta.url));
const FILES = Object.fromEntries(RENDER_FIXTURE.packages.map((n) => [n, readPackageDir(dir(n))]));
const GLUE = { path: RENDER_FIXTURE.glue, text: readFileSync(dir(RENDER_FIXTURE.glue), "utf8") };
// the board is as wide as its second pin makes it
const GROWS = 'extent: (record) => ({ min: [0, 0], max: [50 + record.pin[1].at[0], 100] })';
const pinsGrown = await plant(FILES.pins, "pins.dialect.js", (t) => t.replace("extent: () => ({ min: [0, 0], max: [200, 100] })", GROWS));
/** The same, its board asking for its cell's width: a tall view that scrolls. */
const pinsScrolls = await plant(pinsGrown, "pins.ui.js", (t) => t.replace('label: "Board", frame: "u",', 'label: "Board", frame: "u", fit: "width",'));

const settle = () => new Promise((r) => setTimeout(r, 0));
const flatten = (n) => (n instanceof FakeNode ? [n, ...n.children.flatMap(flatten)] : []);

/**
 * The fixture on a stage: a session, the layout the test names (the workbench's by default) mounted over the stand-in
 * DOM, and two frames in.
 */
async function bench({ pins = pinsGrown, layout, importModule } = {}) {
  const loaded = await loadWorkbench({ packages: { ...FILES, pins }, glue: GLUE }, env);
  assert.deepEqual(loaded.diagnostics.filter((d) => d.severity === "error"), []);
  const f = frames();
  const session = createSession(loaded, { requestFrame: f.requestFrame });
  session.start(); f.tick(0); f.tick(16);
  const doc = new FakeDocument();
  const box = new FakeNode("div");
  box.ownerDocument = doc;
  const listed = [];
  const stage = createViewStage({
    box, session, layout: layout?.(session.layout) ?? session.layout,
    moduleUrl: (leaf) => ({ url: leaf.render ?? leaf.module ?? "x" }), importModule: importModule ?? (async () => ({ render: () => "" })),
    listed: (ds) => listed.push(...ds), generated: () => null, live: () => true,
  });
  await settle();
  let ms = 16;
  /** One display frame of the run and of the stage, with whatever the stage asked for outside it. */
  const frame = () => { ms += 16; f.tick(ms); stage.frame(); for (const fn of painted.splice(0)) fn(); };
  frame(); frame();
  const nodes = () => flatten(box);
  const slot = (view) => nodes().find((n) => n.attrs["data-view"] === view);
  const el = (view) => slot(view).children.find((n) => n.listeners?.["wb-grip"]);
  const fitOf = (n) => { let x = n; while (x && !/^view-fit/.test(x.attrs.class ?? "")) x = x.parentNode; return x; };
  /** Presses the pointer on a view's slot. */
  const press = (view = "board.view.board", pointerId = 1) => {
    const ev = { type: "pointerdown", pointerId, pointerType: "mouse", isPrimary: true, button: 0, buttons: 1 };
    doc.emit("pointerdown", ev); slot(view).emit("pointerdown", ev);
  };
  const pointer = (type, o = {}) => doc.emit(type, { type, pointerId: 1, pointerType: "mouse", isPrimary: true, buttons: type === "pointermove" ? 1 : 0, ...o });
  /** The view's `wb-grip` for its second pin. */
  const grip = (phase, at) => el("board.view.board").emit("wb-grip", { detail: { grip: "move", index: 1, ...(at ? { at } : {}), phase } });
  const shown = (view = "board.view.board") => el(view).snapshot;
  const pinX = () => session.page.run.state("board").pins[1].x;
  /** A drag of the second pin from where it stands at the start, [150, 20], to a point. */
  const drag = (to) => { grip("preview", [150, 20]); grip("preview", to); };
  return { session, stage, doc, box, slot, el, fitOf, press, pointer, grip, drag, shown, pinX, frame, listed, nodes };
}

/**
 * Where a still pointer is in the frame the view shows: the slot fitted whole in a cell 800 by 600 pixels and
 * centered, as host.css lays it out, and the point read against the extent in the view's snapshot, as kit/view's shell
 * reads it. The pointer is at `px`, `py` in the cell.
 */
function framePointOf(b, px, py) {
  const [w, h] = b.slot("board.view.board").style.aspectRatio.split("/").map(Number);
  const width = Math.min(800, 600 * (w / h)), height = width / (w / h);
  const left = (800 - width) / 2, top = (600 - height) / 2;
  const { min, max } = b.shown().frame.extent;
  return [min[0] + ((px - left) / width) * (max[0] - min[0]), min[1] + ((py - top) / height) * (max[1] - min[1])];
}

/** The board's own stack in the workbench's layout, or the board alone fitted whole. */
const ALONE = (layout) => layout.items[0].items[0];

test("a still pointer on a Grip that grows its frame gives a still value: the view is not re-fitted under it", async () => {
  const b = await bench({ layout: ALONE });
  const start = b.shown().frame.extent;
  const style = { ...b.slot("board.view.board").style };
  b.press();
  b.grip("preview", framePointOf(b, 600, 180));
  const seen = [];
  for (let i = 0; i < 6; i++) {
    b.grip("preview", framePointOf(b, 700, 300));
    b.frame(); b.frame();
    seen.push(b.pinX());
  }
  assert.notEqual(b.session.page.run.state("board").pins[1].x, 150, "the drag moved the pin");
  assert.deepEqual(seen, Array(6).fill(seen[0]), "the same pointer, the same value");
  assert.deepEqual(b.shown().frame.extent, start, "the view is shown in the extent the pointer went down on");
  assert.equal(b.shown().state.pins[1].x, seen[0], "and with the state of now");
  assert.equal(b.slot("board.view.board").style.aspectRatio, style.aspectRatio);
  assert.equal(b.slot("board.view.board").style.width, style.width);
  assert.ok(Object.isFrozen(b.shown()) && Object.isFrozen(b.shown().frame), "the snapshot a view is handed stays frozen");
});

test("the release re-fits: a commit and then the pointer's own up, with the view's last point read in the held frame", async () => {
  const b = await bench({ layout: ALONE });
  b.press();
  b.drag([180, 20]);
  b.frame();
  assert.deepEqual(b.shown().frame.extent.max, [200, 100]);
  b.pointer("pointerup");
  assert.deepEqual(b.shown().frame.extent.max, [200, 100], "nothing re-fits while the release is still being heard");
  b.grip("commit", [180, 20]);
  await settle();
  b.frame();
  assert.deepEqual(b.shown().frame.extent.max, [50 + b.pinX(), 100]);
  assert.equal(b.slot("board.view.board").style.aspectRatio, `${50 + b.pinX()} / 100`);
});

test("a release with nothing new to show still re-fits: the pointer's up is enough", async () => {
  const b = await bench({ layout: ALONE });
  b.session.pause();
  b.frame();
  b.press();
  b.drag([180, 20]);
  b.frame(); b.frame();
  assert.deepEqual(b.shown().frame.extent.max, [200, 100]);
  b.pointer("pointerup");
  await settle();
  b.frame();
  assert.deepEqual(b.shown().frame.extent.max, [230, 100]);
});

test("a cancel puts the value back and shows it", async () => {
  const b = await bench({ layout: ALONE });
  b.press();
  b.drag([180, 20]);
  b.frame();
  b.grip("cancel");
  b.pointer("pointercancel");
  await settle();
  b.frame();
  assert.equal(b.pinX(), 150);
  assert.deepEqual(b.shown().frame.extent.max, [200, 100]);
});

/** Each way a pointer goes with no up of its own: the view must not stay at the old fit. */
const GONE = {
  "a pointercancel": (b) => b.pointer("pointercancel"),
  "a lost capture nobody takes over": (b) => b.pointer("lostpointercapture"),
  "a move with no button down (the up never came)": (b) => b.pointer("pointermove", { buttons: 0 }),
  "a new press of the same kind of pointer elsewhere": (b) => b.pointer("pointerdown", { pointerId: 2, buttons: 1 }),
};
for (const [what, go] of Object.entries(GONE)) {
  test(`${what} re-fits the view`, async () => {
    const b = await bench({ layout: ALONE });
    b.press();
    b.drag([180, 20]);
    b.frame();
    assert.deepEqual(b.shown().frame.extent.max, [200, 100]);
    go(b);
    await settle();
    b.frame();
    assert.deepEqual(b.shown().frame.extent.max, [230, 100]);
  });
}

test("a capture that passes from a handle to its view (a touch's) holds on, and so does another pointer's up", async () => {
  const b = await bench({ layout: ALONE });
  b.press();
  b.drag([180, 20]);
  b.pointer("lostpointercapture");
  b.pointer("gotpointercapture");
  b.pointer("pointerup", { pointerId: 7 });
  b.pointer("pointermove", { pointerId: 7, buttons: 0 });
  await settle();
  b.frame();
  assert.deepEqual(b.shown().frame.extent.max, [200, 100]);
});

test("a rebuild with no pointer on a view re-fits at once, one that follows a drag too", async () => {
  const b = await bench({ layout: ALONE });
  b.drag([180, 20]);
  b.frame();
  assert.deepEqual(b.shown().frame.extent.max, [230, 100]);
  b.press(); b.pointer("pointerup");
  await settle();
  b.drag([190, 20]);
  b.frame();
  assert.deepEqual(b.shown().frame.extent.max, [240, 100]);
});

test("a run moved under a held pointer (a scrub, a new text) re-fits at once, and then holds the new geometry", async () => {
  const b = await bench({ layout: ALONE });
  b.press();
  b.drag([180, 20]);
  b.frame();
  b.session.scrub(0);
  b.frame();
  assert.deepEqual(b.shown().frame.extent.max, [200, 100], "the scrubbed moment's");
  b.session.scrub(1000);
  b.frame();
  assert.deepEqual(b.shown().frame.extent.max, [200, 100], "the top, its preview withdrawn");
  b.drag([190, 20]);
  b.frame();
  assert.deepEqual(b.shown().frame.extent.max, [200, 100], "held again from what the drops left on screen");
  b.pointer("pointerup");
  await settle();
  b.frame();
  assert.deepEqual(b.shown().frame.extent.max, [240, 100]);
});

test("a view that asked for its cell's width keeps its slot while held, and its scroll box is the area a release may be in", async () => {
  const b = await bench({ pins: pinsScrolls, layout: ALONE });
  const slot = b.slot("board.view.board");
  assert.equal(slot.style.width, "100%");
  b.press();
  b.drag([180, 20]);
  b.frame();
  assert.equal(slot.style.aspectRatio, "200 / 100");
  b.pointer("pointerup");
  await settle();
  b.frame();
  assert.equal(slot.style.aspectRatio, "230 / 100");
});

test("while a re-fit is held back the view's cell holds a release, not just the old box: the drag may end where the view will be", async () => {
  const b = await bench({ layout: ALONE });
  const slot = b.slot("board.view.board"), cell = b.fitOf(slot);
  assert.ok(AREA_ATTR in slot.attrs && !(AREA_ATTR in cell.attrs));
  b.press();
  b.frame();
  assert.ok(AREA_ATTR in slot.attrs && !(HELD_ATTR in cell.attrs), "a press that changes no geometry changes nothing");
  b.drag([180, 20]);
  b.frame();
  assert.ok(AREA_ATTR in cell.attrs && HELD_ATTR in cell.attrs && !(AREA_ATTR in slot.attrs));
  b.pointer("pointerup");
  assert.ok(AREA_ATTR in cell.attrs, "still there while the view reads the release");
  await settle();
  b.frame();
  assert.ok(AREA_ATTR in slot.attrs && !(AREA_ATTR in cell.attrs) && !(HELD_ATTR in cell.attrs));
});

test("a stack is held as a whole: no layer moves under the pointer, and it is planned again on the release", async () => {
  const b = await bench();
  const stack = b.nodes().find((n) => n.attrs.class === "view-stack");
  const layer = b.nodes().find((n) => n.attrs.class === "view-layer" );
  const was = { box: stack.style.aspectRatio, width: layer.style.width, transform: layer.style.transform, plate: b.shown("plate.view.plate").frame.extent };
  assert.equal(was.box, "200 / 100");
  b.press("plate.view.plate");
  b.drag([180, 20]);
  b.frame(); b.frame();
  assert.deepEqual({ box: stack.style.aspectRatio, width: layer.style.width, transform: layer.style.transform, plate: b.shown("plate.view.plate").frame.extent }, was);
  assert.deepEqual(b.shown().frame.extent.max, [200, 100]);
  assert.ok(HELD_ATTR in b.fitOf(stack).attrs && AREA_ATTR in b.fitOf(stack).attrs && !(AREA_ATTR in stack.attrs));
  b.pointer("pointerup");
  await settle();
  b.frame();
  assert.equal(stack.style.aspectRatio, "230 / 100");
  assert.notEqual(layer.style.width, was.width);
  assert.ok(AREA_ATTR in stack.attrs && !(HELD_ATTR in b.fitOf(stack).attrs));
});

test("a custom element is handed the held extent too, so what it draws agrees with its slot", async () => {
  const custom = (layout) => { const { render, ...leaf } = ALONE(layout); return { ...leaf, element: "x-board", module: "board.js" }; };
  const b = await bench({ layout: custom });
  const seen = [];
  Object.defineProperty(b.el("board.view.board"), "snapshot", { set: (s) => { seen.push([s.frame.extent.max[0], s.state.pins[1].x]); }, get: () => null });
  b.press();
  b.drag([180, 20]);
  b.frame();
  assert.deepEqual(seen.at(-1), [200, 180]);
  assert.equal(b.slot("board.view.board").style.aspectRatio, "200 / 100");
});

test("a view that fails while it is held is shown by its text, and the release leaves nothing held", async () => {
  const b = await bench({ layout: ALONE });
  b.press();
  Object.defineProperty(b.el("board.view.board"), "snapshot", { set: () => { throw new Error("planted"); }, get: () => null, configurable: true });
  b.drag([180, 20]);
  b.frame();
  assert.deepEqual(b.listed.filter((d) => d.code === "H015").length, 1);
  assert.ok(HELD_ATTR in b.fitOf(b.slot("board.view.board")).attrs);
  // its element left the page, so the capture is lost at the document and no up of it is heard by the view
  b.pointer("lostpointercapture");
  await settle();
  b.frame();
  assert.ok(!(HELD_ATTR in b.fitOf(b.slot("board.view.board")).attrs));
});

test("only the box under the pointer is held: a view elsewhere re-fits at once, as for an input dragged in another view", async () => {
  const b = await bench();
  b.press("board.view.panel");
  b.drag([180, 20]);
  b.frame();
  assert.deepEqual(b.shown().frame.extent.max, [230, 100]);
  assert.equal(b.nodes().find((n) => n.attrs.class === "view-stack").style.aspectRatio, "230 / 100");
});

test("two pointers on two boxes hold each until its own is let go", async () => {
  const b = await bench();
  b.press("board.view.board");
  b.press("board.view.panel", 2);
  b.drag([180, 20]);
  b.frame();
  b.pointer("pointerup", { pointerId: 1 });
  await settle();
  b.frame();
  assert.deepEqual(b.shown().frame.extent.max, [230, 100]);
});

test("a layout that goes takes its document listeners with it", async () => {
  const b = await bench({ layout: ALONE });
  assert.ok(Object.values(b.doc.listeners).some((l) => l.length));
  b.stage.destroy();
  assert.deepEqual(Object.values(b.doc.listeners).filter((l) => l.length), []);
});

// A browser lays this out; here the rule is read from the sheet, as view-slot-fill.test.js reads the slot's.
test("while held back, a view fitted whole draws past its old box into its own, and no scroll box gains or loses a scrollbar", () => {
  const css = readFileSync(new URL("../host.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
  const held = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map(([, s, body]) => ({ selector: s.trim(), body: body.trim() })).filter((r) => r.selector.includes(`[${HELD_ATTR}]`));
  assert.ok(held.every((r) => r.selector.startsWith(`.view-fit[${HELD_ATTR}]:not(.scroll)`)), "a scrolling box is left as it is");
  assert.ok(held.some((r) => r.selector === `.view-fit[${HELD_ATTR}]:not(.scroll)` && /overflow:\s*clip/.test(r.body)), "nothing drawn past the cell gives it a scrollbar");
  assert.ok(held.some((r) => /overflow:\s*visible/.test(r.body) && /\.view-stack/.test(r.selector) && /wb-view > svg\b/.test(r.selector) && /svg\[wb-layer="frame"\]/.test(r.selector)));
});
