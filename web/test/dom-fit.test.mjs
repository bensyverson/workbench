// A uniform frame's lifted layers sit inside the fitted drawing, not the whole box (`wb-fit`, `[land.units]`): the core
// says each layer's place as fractions of the drawing (`wb-fx`, `wb-fy`; a canvas also `wb-fw`, `wb-fh`) and the root's
// proportions (`wb-aspect`); the page puts them where the SVG's `meet` puts the geometry.
import { test } from "node:test";
import assert from "node:assert/strict";
import { fitLayers } from "../dom.js";
import { El_, installViewDom } from "./view-dom.mjs";

const SVG = "http://www.w3.org/2000/svg";

/** A uniform root of `w` by `h` pixels and proportions `aspect`, holding a handle layer and a canvas layer. */
function rig(w, h, aspect) {
  const { doc } = installViewDom();
  const el = (tag, attrs = {}) => {
    const e = new El_(tag, SVG);
    e.ownerDocument = doc;
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
    return e;
  };
  const root = el("svg", { "wb-fit": "uniform", "wb-aspect": aspect });
  root.box = { left: 0, top: 0, width: w, height: h };
  const frame = el("svg", { "wb-layer": "frame" });
  const handle = el("svg", { "wb-layer": "at", x: "25%", y: "50%", "wb-fx": "0.25", "wb-fy": "0.5" });
  const canvas = el("foreignObject", { x: "0%", y: "0%", width: "50%", height: "100%", "wb-fx": "0", "wb-fy": "0", "wb-fw": "0.5", "wb-fh": "1" });
  const surface = el("svg", { "wb-layer": "at" });
  surface.appendChild(canvas);
  for (const c of [frame, handle, surface]) root.appendChild(c);
  return { root, handle, canvas };
}

test("a wide box letterboxes a square drawing: a handle lands at its point inside the drawing", () => {
  const { root, handle } = rig(600, 300, "1");
  fitLayers(root);
  // the drawing is 300 by 300, centered: it starts at x 150
  assert.equal(handle.getAttribute("x"), "225");
  assert.equal(handle.getAttribute("y"), "150");
});

test("a tall box letterboxes the other way", () => {
  const { root, handle } = rig(300, 600, "1");
  fitLayers(root);
  assert.equal(handle.getAttribute("x"), "75");
  assert.equal(handle.getAttribute("y"), "300");
});

test("a canvas is placed and sized as the drawing's fractions", () => {
  const { root, canvas } = rig(600, 300, "2");
  fitLayers(root);
  // 2 : 1 fills the box: no spare space
  assert.deepEqual(
    ["x", "y", "width", "height"].map((k) => canvas.getAttribute(k)),
    ["0", "0", "300", "300"],
  );
  const wide = rig(600, 600, "2");
  fitLayers(wide.root);
  // the drawing is 600 by 300, centered vertically
  assert.deepEqual(
    ["x", "y", "width", "height"].map((k) => wide.canvas.getAttribute(k)),
    ["0", "150", "300", "300"],
  );
});

test("a box with no size yet is left as the core drew it", () => {
  const { root, handle } = rig(0, 0, "1");
  fitLayers(root);
  assert.equal(handle.getAttribute("x"), "25%");
});

/** A stacked pane of `w` by `h` pixels and proportions `aspect`, one partial layer's box at drawing fractions `f`. */
function stackPane(w, h, aspect, f) {
  const { doc } = installViewDom();
  const el = (tag, attrs = {}) => {
    const e = new El_(tag);
    e.ownerDocument = doc;
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
    return e;
  };
  const pane = el("div", { class: "wb-bench-pane wb-stack", "wb-fit": "uniform", "wb-aspect": aspect });
  pane.box = { left: 0, top: 0, width: w, height: h };
  const layer = el("div", { class: "wb-layer wb-hits-marked", ...f });
  pane.appendChild(layer);
  return { pane, layer };
}

test("a stacked layer's box is placed inside the fitted drawing, not the whole pane", () => {
  // a square drawing letterboxed in the wide pane: 300 by 300 at x 150; the layer at fractions 0.25, 0.25, 0.5, 0.5
  // of the drawing lies at pixels 225, 75, 150, 150
  const { pane, layer } = stackPane(600, 300, "1", { "wb-fx": "0.25", "wb-fy": "0.25", "wb-fw": "0.5", "wb-fh": "0.5" });
  fitLayers(pane);
  assert.equal(layer.getAttribute("style"), "left:225px;top:75px;width:150px;height:150px");
});

test("a stacked layer over a bottom that fills its pane keeps the core's percents", () => {
  // the drawing is the pane's proportions: no spare space, and the fractions are the pane's own
  const { pane, layer } = stackPane(600, 300, "2", { "wb-fx": "0.25", "wb-fy": "0.25", "wb-fw": "0.5", "wb-fh": "0.5" });
  fitLayers(pane);
  assert.equal(layer.getAttribute("style"), "left:150px;top:75px;width:300px;height:150px");
});

test("a stacked pane marked wb-fit is watched, so its layers are placed again when the pane is resized", async () => {
  const { OP, VIEW_NODE_BASE } = await import("../abi.js");
  const { createDom } = await import("../dom.js");
  const A = VIEW_NODE_BASE;
  const enc = new TextEncoder();
  const frame = (ops) => {
    const words = [];
    const chunks = [];
    let at = 0;
    for (const [op, ...args] of ops) {
      words.push(op);
      for (const a of args) {
        if (typeof a === "string") {
          const b = enc.encode(a);
          words.push(at, b.length);
          chunks.push(b);
          at += b.length;
        } else words.push(a);
      }
    }
    const blob = new Uint8Array(at);
    let o = 0;
    for (const c of chunks) { blob.set(c, o); o += c.length; }
    const dec = new TextDecoder();
    return { patches: Uint32Array.from(words), str: (off, len) => dec.decode(blob.subarray(off, off + len)) };
  };
  const observed = [];
  const cbs = [];
  globalThis.ResizeObserver = class {
    constructor(cb) { cbs.push(cb); }
    observe(el) { observed.push(el); }
    unobserve() {}
    disconnect() {}
  };
  try {
    const { root } = installViewDom();
    const dom = createDom(root, { event: () => {}, mountEditor() {}, view: () => {} });
    dom.apply(frame([
      [OP.CREATE, A, 0, 0, "div"], [OP.CREATE, A + 1, A, 0, "div"],
      [OP.ATTR, A + 1, "wb-fx", "0.25"], [OP.ATTR, A + 1, "wb-fy", "0.25"], [OP.ATTR, A + 1, "wb-fw", "0.5"], [OP.ATTR, A + 1, "wb-fh", "0.5"],
      [OP.ATTR, A, "wb-aspect", "1"], [OP.ATTR, A, "wb-fit", "uniform"],
    ]));
    const pane = root.childNodes[0];
    assert.ok(observed.includes(pane), "the pane is observed for resizes");
    pane.box = { left: 0, top: 0, width: 600, height: 300 };
    for (const cb of cbs) cb([{ target: pane, contentRect: { width: 600, height: 300 } }]);
    assert.equal(pane.childNodes[0].getAttribute("style"), "left:225px;top:75px;width:150px;height:150px");
  } finally {
    delete globalThis.ResizeObserver;
  }
});
