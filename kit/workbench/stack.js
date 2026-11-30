// A stack's placement, planned from the composed record and the frames in force: where each view sits in the stack's
// box, which a host turns into CSS. A stack is layout, not a part: it has no output and cannot be wired, since what
// crosses a seam between packages is data, never a picture.

import { FrameGraph } from "../seam/index.js";
import { replan } from "./replan.js";

/** @import { Box, Edge } from "../seam/frames.js" */
/** @import { Composed, ViewLeaf } from "./types.js" */
/** @import { PartFrames } from "./replan.js" */

/**
 * Where one view of a stack sits in the stack's box, as fractions of the box: its corner, its size, and per axis
 * whether the edge mirrors it. The bottom view is the whole box.
 * @typedef {{ left: number, top: number, width: number, height: number, flip: [boolean, boolean] }} Placement
 */

/**
 * Plans a stack for the records in force: the box (the bottom view's frame extent) and each view's placement in it,
 * from its own frame's extent carried through the frame path to the bottom frame. `framesOf` is replan's: each part's
 * frames, extents and Dialect edges now, so a rebuild that moves an extent or an anchored edge moves the placement.
 * A plan that fails (an extent gone, a path gone) is a message, never a throw.
 * @param {Pick<Composed, "parts" | "wires" | "frames">} composed  the composed record in force
 * @param {{ kind: "stack", items: ViewLeaf[] }} node  a stack of the record's layout
 * @param {(part: string) => PartFrames | null} framesOf
 * @returns {{ ok: true, box: Box, items: Placement[] } | { ok: false, message: string }}
 */
export function stackPlan(composed, node, framesOf) {
  const planned = replan(composed, framesOf);
  if (!planned.ok) return { ok: false, message: planned.diagnostics.map((d) => `${d.code} ${d.message}`).join("; ") };
  const graph = new FrameGraph();
  for (const cp of composed.parts) {
    const pf = framesOf(cp.name);
    if (pf) for (const [f, d] of Object.entries(pf.frames)) graph.addNode(`${cp.name}.${f}`, d.dims);
  }
  graph.edges = planned.edges;
  const extent = (/** @type {ViewLeaf} */ v) => framesOf(v.part)?.extents[/** @type {string} */ (v.frame)] ?? null;
  const bottom = node.items[0];
  const boxId = `${bottom.part}.${bottom.frame}`;
  const box = extent(bottom);
  if (!box) return { ok: false, message: `the stack's box is the frame ${boxId}, which has no extent for the record in force` };
  /** @type {Placement[]} */
  const items = [];
  for (const [i, v] of node.items.entries()) {
    if (i === 0) { items.push({ left: 0, top: 0, width: 1, height: 1, flip: [false, false] }); continue; }
    const id = `${v.part}.${v.frame}`;
    const own = extent(v);
    if (!own) return { ok: false, message: `${v.part}.view.${v.view} draws in the frame ${id}, which has no extent for the record in force` };
    const path = graph.path(id, boxId);
    if (!path) return { ok: false, message: `no frame path joins ${id} to ${boxId} for the records in force` };
    items.push(place(own, path.edge, box));
  }
  return { ok: true, box, items };
}

/** A frame's extent carried by an edge into the box's frame, as fractions of the box. @param {Box} own @param {Edge} edge @param {Box} box @returns {Placement} */
function place(own, edge, box) {
  const axis = (/** @type {number} */ i) => {
    const a = own.min[i] * edge.scale[i] + edge.offset[i], b = own.max[i] * edge.scale[i] + edge.offset[i];
    const size = box.max[i] - box.min[i];
    return { at: (Math.min(a, b) - box.min[i]) / size, size: Math.abs(b - a) / size, flip: edge.scale[i] < 0 };
  };
  const x = axis(0), y = axis(1);
  return { left: x.at, top: y.at, width: x.size, height: y.size, flip: [x.flip, y.flip] };
}
