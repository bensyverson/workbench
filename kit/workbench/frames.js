// The frame graph of a workbench: every part's frames, the kit's `s` once, each Dialect's own edges, then each `.edge`
// call in order (S253, S256, S257). A wire's conversions and a stack's placement are paths through it; replan.js makes
// the same graph again from a composed record.

import { FrameGraph, edgeText, SECONDS } from "../seam/index.js";
import { givenEdge, derived, edgeFor, derivationText, edgeForms, isExtentEdge } from "./edges.js";
import { partSide, sideOfEnd } from "./parts.js";
import { atCall } from "./report.js";

/** @import { Path } from "../seam/frames.js" */
/** @import { Part, End } from "./parts.js" */
/** @import { Report } from "./report.js" */
/** @import { Frame } from "./types.js" */

/**
 * @typedef {object} Frames
 * @property {FrameGraph} graph
 * @property {Frame[]} frames  each `.edge` call that planned, in order, as the composed record keeps them
 * @property {Set<string>} refusedPairs  frame pairs a refused `.edge` meant to join: a wire or a stack across one is not also S251
 * @property {(p: Part, frame: string) => string} node  a frame's id in the graph: `<part>.<frame>`, or the kit's s
 * @property {(id: string) => string} frameName  a frame as messages write it: `<dialect>.<frame>`
 * @property {(path: Path) => string} pathText
 */

/** An end's frame id. @param {End} e */
const idOf = (e) => `${e.part.name}.${e.name}`;

/**
 * @param {Map<string, Part>} parts @param {Array<{ a: End, b: End, given: unknown, index: number }>} calls  each `.edge` call whose two ends could be read; `given` undefined where the edge was refused
 * @param {Report} report
 * @returns {Frames}
 */
export function frameGraph(parts, calls, report) {
  const graph = new FrameGraph();
  graph.addNode(SECONDS, 1);
  const node = (/** @type {Part} */ p, /** @type {string} */ f) => (f === SECONDS ? SECONDS : `${p.name}.${f}`);
  const frameName = (/** @type {string} */ id) => { if (id === SECONDS) return SECONDS; const [pn, f] = id.split("."); return `${parts.get(pn)?.dialectName ?? pn}.${f}`; };
  const pathText = (/** @type {Path} */ path) => path.steps.map((s) => `${frameName(s.backward ? s.to : s.from)} → ${frameName(s.backward ? s.from : s.to)} ${s.glue ? `(.edge at line ${s.line})` : `(${s.by}'s edges)`}${s.backward ? " run backward" : ""} ${edgeText(s.edge)}${s.note ? ` ${s.note}` : ""}`).join("; ");

  for (const p of parts.values()) {
    for (const [f, d] of Object.entries(p.frames)) graph.addNode(node(p, f), d.dims);
    for (const e of p.edges) {
      const clash = graph.add({ from: node(p, e.from), to: node(p, e.to), edge: e.edge, by: p.dialectName });
      if (clash) report.error(p.at, "S253", `part '${p.name}': the ${p.dialectName} Dialect's edges relate ${frameName(node(p, e.from))} to ${frameName(node(p, e.to))} twice, and the two disagree: ${pathText(clash.existing)}, against ${edgeText(e.edge)}`, `fix the ${p.dialectName} package's edges(record)`, { from: partSide(p), to: partSide(p) });
    }
  }

  /** @type {Frame[]} */
  const frames = [];
  /** @type {Set<string>} */
  const refusedPairs = new Set();

  /** @param {{ a: End, b: End, given: unknown, index: number }} c */
  function edge({ a, b, given, index }) {
    const at = atCall("edge", index);
    const fa = a.part.frames[a.name], fb = b.part.frames[b.name];
    const sides = { from: sideOfEnd(a), to: sideOfEnd(b) };
    const text = `${a.text}, ${b.text}`;
    const fromId = idOf(a), toId = idOf(b);
    const refuse = (/** @type {string} */ code, /** @type {string} */ message, /** @type {string} */ tip) => {
      for (const k of [`${fromId}|${toId}`, `${toId}|${fromId}`]) refusedPairs.add(k);
      report.error(at, code, message, tip, sides);
    };
    // an edge that did not fit its shape is B004 already: a wire across its frames says nothing more
    if (given === undefined) { for (const k of [`${fromId}|${toId}`, `${toId}|${fromId}`]) refusedPairs.add(k); return; }
    const written = JSON.stringify(given);
    if (a.part === b.part) return refuse("S257", `.edge(${text}) relates two frames of one part; the ${a.part.dialectName} Dialect's own edges(record) relate its frames`, `relate a frame of ${a.part.name} to a frame of another part`);
    if (fa.dims !== fb.dims) {
      if (isExtentEdge(given)) return refuse("S256", `.edge(${text}, ${written}): ${frameName(fromId)} has ${fa.dims} dims and ${frameName(toId)} ${fb.dims}; ${given} maps one extent onto another of the same dims`, "relate frames of the same dims");
      return refuse("S257", `.edge(${text}): ${frameName(fromId)} has ${fa.dims} dims and ${frameName(toId)} ${fb.dims}; an edge joins frames of one dims`, "relate frames of the same dims");
    }
    const g = givenEdge(given, fa.dims);
    if (!g.ok) return refuse("S257", `.edge(${text}, ${written}): ${g.error}`, edgeForms(text, fa.dims));
    const ea = a.part.extents[a.name], eb = b.part.extents[b.name];
    if (derived(g.given) && (!ea || !eb)) {
      const missing = [!ea ? frameName(fromId) : null, !eb ? frameName(toId) : null].filter(Boolean);
      const why = typeof g.given === "string" ? `so ${g.given} has no size to map` : "so an anchored edge has no box to align";
      return refuse("S256", `.edge(${text}, ${written}): ${missing.join(" and ")} declare${missing.length === 1 ? "s" : ""} no extent, ${why}`, `give the edge: .edge(${text}, { scale: …, offset: … })`);
    }
    const line = report.line(at);
    const e = edgeFor(g.given, ea, eb);
    const note = derivationText(g.given, line, ea, eb);
    const clash = graph.add({ from: fromId, to: toId, edge: e, by: "workbench", glue: true, line, ...(note ? { note } : {}) });
    if (clash) return refuse("S253", `.edge(${text}) gives ${edgeText(e)}${note ? ` ${note}` : ""}, and a path already joins the two frames with ${edgeText(clash.existing.edge)}: ${pathText(clash.existing)}`, "remove one of the two, or make them agree");
    frames.push({ from: fromId, to: toId, line, given: g.given, edge: e });
  }
  for (const c of calls) edge(c);
  return { graph, frames, refusedPairs, node, frameName, pathText };
}
