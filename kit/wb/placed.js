// Where things land in a built workbench, for `show`: each part's frames with the extents of its record, every edge
// between frames (each Dialect's own, then each `.edge` call), and where each view of a stack sits in the stack's box,
// planned as the page plans it (kit/workbench's stackPlan).

import { framesFor } from "../define/index.js";
import { stackPlan, isPagePart } from "../workbench/index.js";
import { edgeText } from "../seam/index.js";

/** @typedef {{ address: string, dims: number, extent?: { min: number[], max: number[] } }} FrameShown */
/** `given`: the `.edge` as written, or null for a Dialect's own edge. @typedef {{ from: string, to: string, by: string, given: unknown, scale: number[], offset: number[] }} EdgeShown */
/**
 * One view of a stack: `over` is the bottom view's address (null for the bottom itself), `frame` the box's frame, `min`
 * and `max` where the view lands in it, `mirrored` the axes its edge flips.
 * @typedef {{ view: string, over: string | null, frame: string, min: number[], max: number[], mirrored: string[], hits: string }} StackShown
 */

/** @param {number} x */
const round = (x) => Math.round(x * 1e9) / 1e9;
/** A frame as a workbench file addresses it. @param {string} part @param {string} frame */
const address = (part, frame) => `${part}.frame.${frame}`;
/** The address of a frame's id in the graph, `<part>.<frame>`. @param {string} id */
const addressOf = (id) => { const i = id.indexOf("."); return address(id.slice(0, i), id.slice(i + 1)); };

/** @param {any} loaded  a loaded workbench that composed */
export function placedOf(loaded) {
  const composed = loaded.composed;
  /** Each part's frames for its record, as stackPlan takes them. @type {Map<string, ReturnType<typeof framesFor> & { dialect: string }>} */
  const parts = new Map(composed.parts.filter((/** @type {any} */ p) => !isPagePart(p)).map((/** @type {any} */ p) => {
    const dialect = loaded.packages.find((/** @type {any} */ x) => x.name === p.dialect).loaded.dialect;
    return [p.name, { ...framesFor(dialect, p.record), dialect: p.dialect }];
  }));

  /** @param {string} name @returns {FrameShown[]} */
  const framesOf = (name) => Object.entries(parts.get(name)?.frames ?? {}).map(([f, d]) => {
    const extent = parts.get(name)?.extents[f];
    return { address: address(name, f), dims: d.dims, ...(extent ? { extent: { min: [...extent.min], max: [...extent.max] } } : {}) };
  });

  /** @type {EdgeShown[]} */
  const edges = [
    ...[...parts].flatMap(([name, p]) => p.edges.map((e) => ({ from: address(name, e.from), to: address(name, e.to), by: p.dialect, given: null, scale: e.edge.scale, offset: e.edge.offset }))),
    ...composed.frames.map((/** @type {any} */ f) => ({ from: addressOf(f.from), to: addressOf(f.to), by: "workbench", given: f.given, scale: f.edge.scale, offset: f.edge.offset })),
  ];

  /** @type {StackShown[]} */
  const stacks = [];
  /** @param {any} node */
  const walk = (node) => {
    if (node.kind === "tabs" || node.kind === "split") return node.items.forEach(walk);
    if (node.kind !== "stack") return;
    const plan = stackPlan(composed, node, (name) => parts.get(name) ?? null);
    // a workbench that built plans: one whose stack cannot is S251 or S256, and has no layout
    if (!plan.ok) return;
    const [bottom] = node.items;
    const { min: lo, max: hi } = plan.box;
    node.items.forEach((/** @type {any} */ v, /** @type {number} */ n) => {
      const at = plan.items[n];
      const min = [at.left, at.top].map((x, i) => round(lo[i] + x * (hi[i] - lo[i])));
      const max = [at.width, at.height].map((x, i) => round(min[i] + x * (hi[i] - lo[i])));
      stacks.push({
        view: `${v.part}.view.${v.view}`, over: n === 0 ? null : `${bottom.part}.view.${bottom.view}`, frame: address(bottom.part, bottom.frame),
        min, max, mirrored: ["x", "y"].filter((_, i) => at.flip[i]), hits: v.hits,
      });
    });
  };
  if (composed.layout) walk(composed.layout);

  /** The frame a view draws in, if its UI names one. @param {any} ui @param {string} part @param {string} view */
  const drawsIn = (ui, part, view) => (typeof ui?.views?.[view]?.frame === "string" ? address(part, ui.views[view].frame) : undefined);

  return { framesOf, drawsIn, edges, stacks };
}

/** @param {number[]} v */
const point = (v) => `[${v.join(", ")}]`;

/** @param {FrameShown} f */
export const frameText = (f) => `${f.dims}-D, ${f.extent ? `${point(f.extent.min)} to ${point(f.extent.max)}` : "no extent"}`;

/** @param {EdgeShown} e */
export function edgeRow(e) {
  const from = e.given === null ? `${e.by}'s edges` : typeof e.given === "string" ? `"${e.given}"` : /** @type {any} */ (e.given).anchor ? "an anchor" : ".edge";
  return `${e.from} → ${e.to} ${edgeText(e)}, from ${from}`;
}

/** @param {StackShown} s */
export function stackText(s) {
  const at = `${point(s.min)} to ${point(s.max)}`;
  const where = s.over === null ? `the box: ${s.frame}, ${at}` : `over ${s.over}, at ${at}`;
  return `${where}${s.mirrored.length ? `, mirrored in ${s.mirrored.join(" and ")}` : ""}; hits ${s.hits}`;
}
