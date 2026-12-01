// The frame rule, applied by the shell so an author does not (kit/API.md: a frame fixes where a point lands and
// nothing else; text, stroke widths and handle sizes are CSS pixels). A framed render view returns one <svg> whose
// geometry is in frame units, and marks each label and handle with its frame point, `wb-at="<x> <y>"`, drawing it
// around the origin in pixels. `land` gives the tree the page holds:
//
//   <svg … width="100%" height="100%">                       the author's root: its units are CSS pixels
//     <svg wb-layer="frame" viewBox="<extent>" …>            the geometry, stretched to the box (strokes stay in
//       …                                                     pixels: the shell's style sets non-scaling-stroke)
//     </svg>
//     <svg wb-layer="at" x="<percent>" y="<percent>" …>      one per marked element: its origin is the frame point
//       <g class="wb-upright"> <the element/> </g>            flipped back where a stack mirrors the view; around the
//     </svg>                                                  element, the gesture attributes of what held it
//   </svg>
//
// Nothing is measured. The same author shape lands as the same shape, so the patch (patch.js) updates it in place.

import { atOf } from "./gestures.js";
import { walkMarkup } from "./markup.js";

/** @typedef {import("./markup.js").MarkupNode} MarkupNode */
/** @typedef {{ min: number[], max: number[] }} Extent */

/** A number for an attribute, without float noise. @param {number} x */
const num = (x) => String(Number(x.toFixed(6)));

/** Whether an extent is a 2-D box with area. @param {unknown} e @returns {e is Extent} */
export function isBox(e) {
  const x = /** @type {any} */ (e);
  return !!x && Array.isArray(x.min) && Array.isArray(x.max) && x.min.length >= 2 && x.max.length >= 2
    && [0, 1].every((i) => Number.isFinite(x.min[i]) && Number.isFinite(x.max[i]) && x.max[i] !== x.min[i]);
}

/**
 * Lands a render view's tree in its frame. With no extent (a view with no frame, or a frame with no box) the tree is
 * the page's as written, and a `wb-at` in it is a problem.
 * @param {Array<MarkupNode | string>} nodes @param {Extent | null | undefined} extent
 * @returns {{ nodes: Array<MarkupNode | string>, problems: Array<{ message: string, fix: string }> }}
 */
export function land(nodes, extent) {
  /** @type {Array<{ message: string, fix: string }>} */
  const problems = [];
  if (!isBox(extent)) {
    walkMarkup(nodes, (n) => { if ("wb-at" in n.attrs) problems.push({ message: `<${n.tag} wb-at=${JSON.stringify(n.attrs["wb-at"])}> is in a view with no frame: a frame point lands only in a view that declares one`, fix: 'give the view a frame (views: { <view>: { …, frame: "<frame>" } }), or place the element with CSS and remove wb-at' }); });
    return { nodes, problems };
  }
  const root = nodes.length === 1 && typeof nodes[0] !== "string" && nodes[0].tag === "svg" ? nodes[0] : null;
  if (!root) {
    problems.push({ message: `a view with a frame gives one <svg> root, and this gives ${nodes.length === 1 ? `<${typeof nodes[0] === "string" ? "text" : nodes[0].tag}>` : `${nodes.length} roots`}`, fix: "return <svg> … </svg>: the geometry in frame units, each label and handle marked wb-at" });
    return { nodes, problems };
  }
  if ("viewBox" in root.attrs) problems.push({ message: "the root <svg> has a viewBox; the shell sets it from the frame's extent, so leave it out", fix: "remove viewBox, and write the geometry in frame units" });
  const [x0, y0] = extent.min, w = extent.max[0] - extent.min[0], h = extent.max[1] - extent.min[1];
  /** The marked elements, lifted out of the scaled geometry in document order. @type {MarkupNode[]} */
  const lifted = [];
  /**
   * `around`: the gesture attributes of each element around these that has any, outermost first. A lifted element is
   * wrapped in them again, so it stays part of a handle or a target: for a press, a click and a drag's search.
   * @param {Array<MarkupNode | string>} children @param {Array<Record<string, string>>} around @returns {Array<MarkupNode | string>}
   */
  const geometry = (children, around) => children.flatMap((/** @returns {Array<MarkupNode | string>} */ (c) => {
    if (typeof c === "string") return [c];
    if ("wb-at" in c.attrs) {
      const at = atOf(c.attrs["wb-at"]);
      if (!at) return [];   // gestures.js says what is wrong with it
      const held = around.reduceRight((/** @type {MarkupNode} */ inner, attrs) => ({ tag: "g", attrs, children: [inner] }), c);
      lifted.push({ tag: "svg", attrs: { "wb-layer": "at", x: `${num((at[0] - x0) / w * 100)}%`, y: `${num((at[1] - y0) / h * 100)}%`, overflow: "visible" }, children: [{ tag: "g", attrs: { class: "wb-upright" }, children: [held] }] });
      return [];
    }
    if (c.tag === "text") problems.push({ message: "a <text> in the geometry is sized in frame units, a few pixels high in one frame and huge in another: mark it with wb-at", fix: 'mark it with its frame point and write it around the origin in pixels: <text wb-at="<x> <y>" dx="<pixels>" dy="<pixels>">…</text>' });
    const own = Object.entries(c.attrs).filter(([k]) => k.startsWith("wb-"));
    return [{ ...c, children: geometry(c.children, own.length ? [...around, Object.fromEntries(own)] : around) }];
  }));
  const frame = { tag: "svg", attrs: { "wb-layer": "frame", viewBox: `${num(x0)} ${num(y0)} ${num(w)} ${num(h)}`, preserveAspectRatio: "none", width: "100%", height: "100%", overflow: "visible" }, children: geometry(root.children, []) };
  return { nodes: [{ tag: "svg", attrs: { ...root.attrs, width: "100%", height: "100%" }, children: [frame, ...lifted] }], problems };
}
