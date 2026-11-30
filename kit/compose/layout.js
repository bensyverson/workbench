// A composition's layout (project/2026-11-29-view-contract-draft.md, "Layout"): `.show(<layout>)` over the parts'
// `.view.<view>` handles and the generated views' names, made with `tabs`, `split` and `stack` (kit/define's, since a
// package's UI declares its own layout with the same three). This module judges one at composition (judgeLayout:
// each view against its part's UI, each stack against the frame graph) and plans
// a stack's placement from the frames in force (stackPlan), which a host turns into CSS. A stack is layout, not a
// part: it has no output and cannot be wired, since what crosses a seam between packages is data, never a picture.

import { isHandle, handleInfo, handleText } from "../define/handles.js";
import { didYouMean } from "../define/codes.js";
import { isLayout, layoutProblems, GENERATED_VIEWS, tabs } from "../define/ui/layout.js";
import { SHELL_TAG } from "../define/ui/elements.js";
import { FrameGraph } from "../seam/index.js";
import { noPathFix } from "./edges.js";
import { replan } from "./replan.js";

/** @import { Handle } from "../define/handles.js" */
/** @import { Box, Edge } from "../seam/frames.js" */

/**
 * The layout's codes, in a table of their own: a view a part lacks is S111, a part not in the composition S102, a
 * stack's frames S251 and S256, as elsewhere.
 */
export const LAYOUT_CODES = Object.freeze({
  S405: "A malformed layout: not made by tabs, split or stack; a leaf that is neither a part's .view handle nor a generated view's name; empty tabs; a split with fewer than two items, a direction other than row or column, or fractions that are not one positive number per item; a stack of fewer than two views, or one holding a layout, a generated view, a view with no frame or a frame that is not 2-D; a view placed twice",
});

/**
 * A placed view as the composed record keeps it: its part and name, its custom element and module (the package's UI's),
 * its label (its name when the UI gives none) and its frame (null when it declares none). In a stack, every view but
 * the bottom one also carries the frame ids its placement runs between (`from`, its own; `to`, the bottom view's).
 * @typedef {{ kind: "view", part: string, view: string, element: string, module: string, label: string, frame: string | null, render?: string, fit?: "width", from?: string, to?: string }} ViewLeaf
 */
/** @typedef {ViewLeaf | { kind: "generated", name: string } | { kind: "tabs", items: PlacedNode[] } | { kind: "split", direction: "row" | "column", fractions: number[], items: PlacedNode[] } | { kind: "stack", items: ViewLeaf[] }} PlacedNode */

/** @param {unknown} h @returns {h is Handle} */
export const isViewHandle = (h) => isHandle(h) && handleInfo(h).side === "view";
/** Whether `.show` was given a layout: one made by tabs, split or stack, or one view's handle alone. @param {unknown} v */
export const isShownLayout = (v) => isLayout(v) || isViewHandle(v);

/**
 * What analyze.js gives: the parts, the frame graph and its helpers, each part's UI among the packages, and whether
 * any package was given (a part's views are its UI's, so without them the kit knows none).
 * @typedef {object} LayoutContext
 * @property {Map<object, any>} parts @property {Set<any>} broken
 * @property {(at: any, code: string, message: string, fix: string, sides?: Record<string, unknown>) => void} add
 * @property {(p: any) => any} uiOf @property {boolean} packagesGiven
 * @property {FrameGraph} graph @property {Set<string>} refusedPairs
 * @property {(p: any, f: string) => string} node @property {(id: string) => string} frameName
 */

/** @param {any} p @param {string} name @param {Record<string, any>} v @returns {ViewLeaf} */
const viewLeaf = (p, name, v) => {
  // a view that declares render is mounted in the kit's one shell element, and its module is the render file
  const render = typeof v.render === "string" ? v.render : null;
  return {
    kind: "view", part: p.name, view: name, element: render === null ? String(v.element) : SHELL_TAG, module: render ?? String(v.module),
    label: typeof v.label === "string" ? v.label : name, frame: typeof v.frame === "string" ? v.frame : null,
    ...(render === null ? {} : { render }), ...(v.fit === "width" ? { fit: /** @type {const} */ ("width") } : {}),
  };
};

/**
 * Judges the layout a glue's `.show` was given and gives it as the record keeps it, or null after its diagnostics.
 * @param {unknown} value @param {any} at  the `.show` call @param {LayoutContext} ctx
 * @returns {PlacedNode | null}
 */
export function judgeLayout(value, at, ctx) {
  /** @type {Set<string>} */
  const placed = new Set();
  const once = (/** @type {string} */ key, /** @type {string} */ what) => {
    if (placed.has(key)) { ctx.add(at, "S405", `.show: ${what} is placed twice: a view is one element, in one place`, "place each view once"); return false; }
    placed.add(key);
    return true;
  };
  let ok = true;
  const { problems, tree } = layoutProblems(value, [], (leaf, _path, where) => {
    const got = glueLeaf(leaf, where, at, ctx, once);
    if (!got) ok = false;
    return got;
  });
  for (const p of problems) ctx.add(at, "S405", `.show: ${p.message}`, p.tip);
  if (problems.length || !ok || !tree) return null;
  return stacksJoin(tree, at, ctx) ? tree : null;
}

/**
 * One leaf of a glue's layout: a generated view's name, or a part's `.view.<view>` handle.
 * @param {unknown} leaf @param {{ stack: number | null }} where @param {any} at @param {LayoutContext} ctx @param {(key: string, what: string) => boolean} once
 * @returns {ViewLeaf | { kind: "generated", name: string } | null}
 */
function glueLeaf(leaf, where, at, ctx, once) {
  const names = `a generated view's name is one of: ${GENERATED_VIEWS.join(", ")}`;
  if (typeof leaf === "string") {
    if (!GENERATED_VIEWS.includes(leaf)) { ctx.add(at, "S405", `.show: '${leaf}' is no generated view.${didYouMean(leaf, [...GENERATED_VIEWS])} A part's view is placed by its handle, <part>.view.<view>`, names); return null; }
    if (where.stack !== null) { ctx.add(at, "S405", `.show: a stack holds views with frames, and '${leaf}' is a generated view`, "put the generated view beside the stack: split or tabs"); return null; }
    return once(leaf, `the generated view '${leaf}'`) ? { kind: "generated", name: leaf } : null;
  }
  if (!isViewHandle(leaf)) {
    ctx.add(at, "S405", `.show: ${isHandle(leaf) ? `${handleText(leaf)} is ${kindOfHandle(handleInfo(leaf))}, not a view` : `${describe(leaf)} is not a view`}: a layout's leaf is a part's view handle or a generated view's name`, `write <part>.view.<view>; ${names}`);
    return null;
  }
  const p = ctx.parts.get(leaf.program);
  if (!p) { ctx.add(at, "S102", `.show: ${handleText(leaf)} is a handle of a part not in the composition`, `add it first: .part(${leaf.part})`); return null; }
  if (ctx.broken.has(p)) return null;
  const views = /** @type {Record<string, Record<string, any>>} */ (ctx.uiOf(p)?.views ?? {});
  const has = Object.keys(views);
  if (!Object.hasOwn(views, leaf.name)) {
    const fix = !ctx.packagesGiven ? "a part's views come from its package's UI: pass the loaded packages (kit/package's loadPackage results) in the options' packages"
      : has.length ? `use one of: ${has.map((n) => `${p.name}.view.${n}`).join(", ")}` : `declare it in the ${p.dialectName} package's UI: views: { ${leaf.name}: { element: "<package>-<tag>", module: "./<file>.js" } }`;
    ctx.add(at, "S111", `.show: part '${p.name}' (${p.dialectName}${p.version ? ` ${p.version}` : ""}) has no view '${leaf.name}'.${didYouMean(leaf.name, has)} Its views: ${has.length ? has.join(", ") : "none"}`, fix, { from: { part: p.name, dialect: p.dialectName, has } });
    return null;
  }
  return once(handleText(leaf), handleText(leaf)) ? stackable(viewLeaf(p, leaf.name, views[leaf.name]), where, at, ctx) : null;
}

/** What a handle that is no view's is, in words. @param {Handle} h */
const kindOfHandle = (h) => (h.family ? `a family of ${h.side}puts` : h.side === "frame" ? "a frame" : h.side === "param" ? "a param" : `an ${h.side}put`);

/** A view leaf, refused when it sits in a stack and declares no frame. @param {ViewLeaf} v @param {{ stack: number | null }} where @param {any} at @param {LayoutContext} ctx */
function stackable(v, where, at, ctx) {
  if (where.stack === null || v.frame !== null) return v;
  const why = where.stack === 0 ? "the stack's box is its bottom view's frame" : "a stack places each view by its frame";
  ctx.add(at, "S405", `.show: ${v.part}.view.${v.view} is stacked and declares no frame: ${why}`, `give the view one in its package's UI: views: { ${v.view}: { …, frame: "<frame>" } }`);
  return null;
}

/**
 * The layout a shown part's own UI gives the page: its `layout`, its leaves this part's views, or with none its views
 * in tabs; null when the UI declares no views (the part is shown by its Dialect's text).
 * @param {any} p  the shown Part @param {any} at @param {LayoutContext} ctx @returns {PlacedNode | null}
 */
export function partLayout(p, at, ctx) {
  const ui = ctx.uiOf(p);
  const views = /** @type {Record<string, Record<string, any>>} */ (ui?.views ?? {});
  if (!Object.keys(views).length) return null;
  const given = ui.layout ?? tabs(...Object.keys(views));
  // defineUI judged the shape and the names (U022); what is left is the frame graph, which needs the built record
  const { tree } = layoutProblems(given, [], (leaf) => (Object.hasOwn(views, String(leaf)) ? viewLeaf(p, String(leaf), views[String(leaf)]) : { kind: "generated", name: String(leaf) }));
  return tree && stacksJoin(tree, at, ctx) ? tree : null;
}

/**
 * Every stack of a placed layout against the frame graph: each view's frame is 2-D (S405) and has an extent (S256),
 * and every view above the bottom one has a frame path to the bottom view's frame (S251; none
 * when a refused `.frame` meant to join them). Writes each upper view's `from` and `to`.
 * @param {PlacedNode} tree @param {any} at @param {LayoutContext} ctx @returns {boolean}
 */
function stacksJoin(tree, at, ctx) {
  let ok = true;
  /** @param {PlacedNode} n */
  const walk = (n) => {
    if (n.kind === "tabs" || n.kind === "split") { n.items.forEach(walk); return; }
    if (n.kind !== "stack") return;
    const byName = new Map([...ctx.parts.values()].map((p) => [p.name, p]));
    const text = (/** @type {ViewLeaf} */ v) => `${v.part}.view.${v.view}`;
    const bottom = n.items[0];
    const toId = ctx.node(byName.get(bottom.part), /** @type {string} */ (bottom.frame));
    for (const [i, v] of n.items.entries()) {
      const p = byName.get(v.part);
      const frame = /** @type {string} */ (v.frame);
      const id = ctx.node(p, frame);
      const dims = ctx.graph.nodes.get(id);
      if (dims !== 2) { ctx.add(at, "S405", `.show: ${text(v)} is stacked, and its frame ${ctx.frameName(id)} has ${dims} dims: a stack's box is a rectangle, so its views draw in 2-D frames`, "stack views whose frames have 2 dims"); ok = false; continue; }
      if (!p.extents[frame]) {
        ctx.add(at, "S256", `.show: ${text(v)} is stacked, and its frame ${ctx.frameName(id)} declares no extent, so the stack has no ${i === 0 ? "box" : "size to place it at"}`, `declare the frame's extent in the ${p.dialectName} Dialect: frames: { ${frame}: { dims: 2, extent: (record) => ({ min: [<x>, <y>], max: [<x>, <y>] }) } }`);
        ok = false;
        continue;
      }
      if (i === 0) continue;
      if (ctx.graph.path(id, toId)) { v.from = id; v.to = toId; continue; }
      ok = false;
      if (ctx.refusedPairs.has(`${id}|${toId}`)) continue;
      const fa = id.replace(".", ".frame."), fb = toId.replace(".", ".frame.");
      const fit = !!byName.get(bottom.part).extents[/** @type {string} */ (bottom.frame)];
      ctx.add(at, "S251", `.show: ${text(v)} cannot be stacked over ${text(bottom)}: it draws in ${ctx.frameName(id)}; the stack's box is ${ctx.frameName(toId)}, its bottom view's frame, and no frame path joins them`, noPathFix(fa, fb, fit, true));
    }
  };
  walk(tree);
  return ok;
}

/** @param {unknown} v */
function describe(v) {
  if (v === null || v === undefined) return String(v);
  if (typeof v === "function") return "a function";
  if (typeof v !== "object") return JSON.stringify(v) ?? String(v);
  return "an object";
}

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
 * @param {Pick<import("./compose.js").Composed, "parts" | "wires" | "frames">} composed  the composed record in force
 * @param {{ kind: "stack", items: ViewLeaf[] }} node  a stack of the record's layout
 * @param {(part: string) => import("./replan.js").PartFrames | null} framesOf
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
