// What the page shows, as the composed record keeps it: `.show`'s tree walked (a view's handle, a part, a generated
// view's name, a split, tabs or a stack), each view placed once (S405), and every stack against the frame graph (S405,
// S256, S251) with what each of its views takes of the pointer. The shapes judged the tree's form already, and the
// kit its handles.

import { layoutProblems, tabs, GENERATED_VIEWS } from "../define/ui/layout.js";
import { SHELL_TAG, VIEW_HITS } from "../define/ui/elements.js";
import { noPathFix } from "./edges.js";
import { handleForm } from "./parts.js";
import { isStray } from "../define/held.js";

/** @import { Part } from "./parts.js" */
/** @import { Frames } from "./frames.js" */
/** @import { Report } from "./report.js" */
/** @import { ViewLeaf, PlacedNode } from "./types.js" */

/** What judging a placement needs. @typedef {{ parts: Map<string, Part>, frames: Frames, report: Report }} Placing */
/** A place in `.show`'s one argument: keys and indexes. @typedef {Array<string | number>} Path */

/** What a view of a stack takes of the pointer when neither the workbench nor its UI says: its marked elements. */
const HITS_DEFAULT = VIEW_HITS[0];

/** @param {string} part @param {string} name @param {Record<string, any>} v  the view as its package's UI declares it @returns {ViewLeaf} */
const viewLeaf = (part, name, v) => {
  // a view that declares render is mounted in the kit's one shell element, and its module is the render file; a panel
  // has no element, since the kit lays it out itself
  const render = typeof v.render === "string" ? v.render : null;
  const panel = typeof v.panel === "string" ? v.panel : null;
  return {
    kind: "view", part, view: name, element: panel !== null ? null : render === null ? String(v.element) : SHELL_TAG, module: panel ?? render ?? String(v.module),
    label: typeof v.label === "string" ? v.label : name, frame: typeof v.frame === "string" ? v.frame : null,
    ...(render === null ? {} : { render }), ...(panel === null ? {} : { panel }), ...(v.fit === "width" ? { fit: /** @type {const} */ ("width") } : {}),
  };
};

/**
 * `.show`'s cell as the composed record keeps it: `show` is the part a bare part names (null otherwise), `layout` the
 * tree of what is placed, or null where nothing is or after a diagnostic.
 * @param {unknown} cell @param {Placing} placing
 * @returns {{ show: string | null, layout: PlacedNode | null }}
 */
export function shown(cell, placing) {
  const { parts, report } = placing;
  /** @type {Set<string>} */
  const placed = new Set();
  /** Where each view leaf was written, for what its stack says of it. @type {Map<ViewLeaf, Path>} */
  const from = new Map();
  let ok = true;

  const at = (/** @type {Path} */ path) => ({ slot: "show", arg: 0, path });
  const refuse = (/** @type {Path} */ path, /** @type {string} */ code, /** @type {string} */ message, /** @type {string} */ tip) => { report.error(at(path), code, `.show: ${message}`, tip); ok = false; };
  const once = (/** @type {Path} */ path, /** @type {string} */ key, /** @type {string} */ what) => {
    if (placed.has(key)) { refuse(path, "S405", `${what} is placed twice: a view is one element, in one place`, "place each view once"); return false; }
    placed.add(key);
    return true;
  };

  /** One view of a part, placed; null where the kit refused the handle, or after S405. @param {string} part @param {string} view @param {Path} path @returns {ViewLeaf | null} */
  function view(part, view, path) {
    const declared = parts.get(part)?.ui?.views?.[view];
    if (!declared) { ok = false; return null; }
    if (!once(path, `${part}.view.${view}`, `${part}.view.${view}`)) return null;
    const leaf = viewLeaf(part, view, declared);
    from.set(leaf, path);
    return leaf;
  }

  /** A part's own layout: its UI's, or its views in tabs. @param {Part} p @param {Path} path @returns {PlacedNode | null} */
  function own(p, path) {
    const views = /** @type {Record<string, Record<string, any>>} */ (p.ui?.views ?? {});
    const given = p.ui?.layout ?? tabs(...Object.keys(views));
    // defineUI judged the shape and the names (U022); what is left is each view's one place and the frame graph
    const { tree } = layoutProblems(given, [], (leaf) => {
      const name = String(leaf);
      if (Object.hasOwn(views, name)) return view(p.name, name, path);
      return once(path, name, `the generated view '${name}'`) ? { kind: "generated", name } : null;
    });
    return /** @type {PlacedNode | null} */ (tree);
  }

  /** One item of a stack: a view's handle, or a layer with its `hits`. @param {any} item @param {Path} path */
  function layer(item, path) {
    if ("tool" in item) { refuse(path, "S405", `${item.tool}.view.${item.view} is a tool's view and cannot be in a stack: a tool has no frame`, "put the tool beside the stack, in a row, a col or tabs"); return null; }
    const written = handleForm(item) ? { view: item } : item;
    const h = handleForm(written.view);
    if (!h || isStray(written.view)) { ok = false; return null; }
    const leaf = view(h.part, h.name, path);
    if (leaf && written.hits !== undefined) leaf.hits = written.hits;
    return leaf;
  }

  /** A tool's view, placed; null after S405. A tool is no part: it is told from one by its leaf's kind. @param {any} v @param {Path} path @returns {PlacedNode | null} */
  function tool(v, path) {
    const address = `${v.tool}.view.${v.view}`;
    if (v.panel === undefined) { refuse(path, "S405", `the tool '${v.tool}' has no view '${v.view}'; ${address} names none`, `place one of its views: ${(v.has ?? []).join(", ")}`); return null; }
    if (parts.has(v.tool)) { refuse(path, "S405", `'${v.tool}' is a tool placed here and a part of this workbench, so ${address} could mean either`, "rename the part: a Program's name is yours, a tool's is its package's"); return null; }
    if (!once(path, `tool ${address}`, address)) return null;
    return { kind: "tool", tool: v.tool, view: v.view, label: v.label ?? v.view, panel: v.panel };
  }

  /** @param {any} v @param {Path} path @returns {PlacedNode | null} */
  function walk(v, path) {
    if (typeof v === "string") {
      if (GENERATED_VIEWS.includes(v)) return once(path, v, `the generated view '${v}'`) ? { kind: "generated", name: v } : null;
      const p = parts.get(v);
      if (!p) { ok = false; return null; }
      if (!Object.keys(p.ui?.views ?? {}).length) { refuse(path, "S405", `part '${p.name}' (${p.dialectName}) declares no views, so it has no layout to place in a tree`, `show the part alone, .show(${p.name}), which shows its text; or declare a view in the ${p.dialectName} package's UI`); return null; }
      return own(p, path);
    }
    const h = handleForm(v);
    if (h && isStray(v)) { ok = false; return null; }
    if (h) return view(h.part, h.name, path);
    if ("tool" in v) return tool(v, path);
    if ("dir" in v) return { kind: "split", direction: v.dir, fractions: v.items.map((/** @type {any} */ i) => i.share), items: v.items.map((/** @type {any} */ i, /** @type {number} */ n) => /** @type {PlacedNode} */ (walk(i.cell, [...path, "items", n, "cell"]))) };
    if ("tabs" in v) return { kind: "tabs", items: v.tabs.map((/** @type {any} */ c, /** @type {number} */ n) => /** @type {PlacedNode} */ (walk(c, [...path, "tabs", n]))) };
    return { kind: "stack", items: v.stack.map((/** @type {any} */ i, /** @type {number} */ n) => /** @type {ViewLeaf} */ (layer(i, [...path, "stack", n]))) };
  }

  const bare = typeof cell === "string" && !GENERATED_VIEWS.includes(cell) ? parts.get(cell) : undefined;
  // a part shown alone with no views is shown by its Dialect's text
  if (bare && !Object.keys(bare.ui?.views ?? {}).length) return { show: bare.name, layout: null };
  if (typeof cell === "string" && !bare && !GENERATED_VIEWS.includes(cell)) return { show: null, layout: null };
  const tree = walk(cell, []);
  const sound = ok && tree !== null && stacksJoin(tree, (leaf) => at(from.get(leaf) ?? []), placing);
  return { show: bare ? bare.name : null, layout: sound ? tree : null };
}

/**
 * Every stack of a placed layout against the frame graph: each view has a frame (S405) that is 2-D (S405) and has an
 * extent (S256), and every view above the bottom one has a frame path to the bottom view's frame (S251; none when a
 * refused `.edge` meant to join them). Writes each upper view's `from` and `to`, and every view's `hits`: the
 * workbench's, else its UI's, else "marked".
 * @param {PlacedNode} tree @param {(leaf: ViewLeaf) => import("./report.js").At} at @param {Placing} placing @returns {boolean}
 */
function stacksJoin(tree, at, { parts, frames, report }) {
  const { graph, node, frameName, refusedPairs } = frames;
  let ok = true;
  const partOf = (/** @type {ViewLeaf} */ v) => /** @type {Part} */ (parts.get(v.part));
  const text = (/** @type {ViewLeaf} */ v) => `${v.part}.view.${v.view}`;
  const refuse = (/** @type {ViewLeaf} */ v, /** @type {string} */ code, /** @type {string} */ message, /** @type {string} */ tip) => { report.error(at(v), code, `.show: ${message}`, tip); ok = false; };
  /** @param {PlacedNode} n */
  const walk = (n) => {
    if (n.kind === "tabs" || n.kind === "split") { n.items.forEach(walk); return; }
    if (n.kind !== "stack") return;
    const frameless = n.items.filter((v) => v.frame === null);
    for (const v of frameless) {
      if (v.panel !== undefined) refuse(v, "S405", `${text(v)} is stacked and is a panel, which has no frame`, "put the panel beside the stack, in a row, a col or tabs");
      else refuse(v, "S405", `${text(v)} is stacked and declares no frame: ${v === n.items[0] ? "the stack's box is its bottom view's frame" : "a stack places each view by its frame"}`, `give the view one in its package's UI: views: { ${v.view}: { …, frame: "<frame>" } }`);
    }
    if (frameless.length) return;
    const bottom = n.items[0];
    const toId = node(partOf(bottom), /** @type {string} */ (bottom.frame));
    for (const [i, v] of n.items.entries()) {
      v.hits ??= partOf(v).ui.views[v.view].hits ?? HITS_DEFAULT;
      const p = partOf(v);
      const frame = /** @type {string} */ (v.frame);
      const id = node(p, frame);
      const dims = graph.nodes.get(id);
      if (dims !== 2) { refuse(v, "S405", `${text(v)} is stacked, and its frame ${frameName(id)} has ${dims} dims: a stack's box is a rectangle, so its views draw in 2-D frames`, "stack views whose frames have 2 dims"); continue; }
      if (!p.extents[frame]) { refuse(v, "S256", `${text(v)} is stacked, and its frame ${frameName(id)} declares no extent, so the stack has no ${i === 0 ? "box" : "size to place it at"}`, `declare the frame's extent in the ${p.dialectName} Dialect: frames: { ${frame}: { dims: 2, extent: (record) => ({ min: [<x>, <y>], max: [<x>, <y>] }) } }`); continue; }
      if (i === 0) continue;
      if (graph.path(id, toId)) { v.from = id; v.to = toId; continue; }
      ok = false;
      if (refusedPairs.has(`${id}|${toId}`)) continue;
      const fit = !!partOf(bottom).extents[/** @type {string} */ (bottom.frame)];
      refuse(v, "S251", `${text(v)} cannot be stacked over ${text(bottom)}: it draws in ${frameName(id)}; the stack's box is ${frameName(toId)}, its bottom view's frame, and no frame path joins them`, noPathFix(id.replace(".", ".frame."), toId.replace(".", ".frame."), fit, true));
    }
  };
  walk(tree);
  return ok;
}
