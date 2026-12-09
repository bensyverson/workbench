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
