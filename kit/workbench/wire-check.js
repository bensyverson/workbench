// One wire between two ends that were read: the checks that need both (S112, S114, S102, the seams field by field
// after any rename and wire constant, a frame path and a conversion by kind for each tagged leaf), then the wire.

import { compareSeams, printValue, printSeam, convertText, uniform, stretchEdge, edgeText, SECONDS } from "../seam/index.js";
import { applyRename, applySet } from "./wires.js";
import { paramWireProblems } from "./param-wires.js";
import { planOf, notesOf } from "./replan.js";
import { noPathFix } from "./edges.js";
import { paramSeam } from "../define/handles.js";
import { sideOfEnd } from "./parts.js";

/** @import { Seam } from "../seam/seam.js" */
/** @import { End } from "./parts.js" */
/** @import { Frames } from "./frames.js" */
/** @import { Report, At } from "./report.js" */
/** @import { Conversion, Overflow } from "./types.js" */

/** A wire's options, each filled in. @typedef {{ rename: Record<string, string>, set: Record<string, unknown>, delay: boolean, overflow: Overflow | null }} Options */
/** `into` is "param" for a wire into a param (param-wires.js), which kit/run applies between instants; `auto`, a wire no call writes (auto-wire.js), placed at its part. @typedef {{ from: End, to: End, into: "in" | "param", auto?: true, at: At, convert: Array<Conversion & { text: string }>, rename: Record<string, string>, set: Record<string, unknown>, delay: boolean, overflow: Overflow | null, dropped: string[], fill: Record<string, unknown>, ok: boolean }} Wire */

/** @param {Frames} frames @param {Report} report */
export function createWires(frames, report) {
  /** @type {Wire[]} */
  const wires = [];
  /** Each wired input or param, by its text, with the call that wired it. @type {Map<string, At>} */
  const wired = new Map();
  const { graph, node, frameName, pathText, refusedPairs } = frames;

  /** @param {At} at @param {End} a @param {End} b @param {Options} opts @param {boolean} [auto]  no call writes the wire */
  function join(at, a, b, opts, auto = false) {
    const pa = a.part, pb = b.part;
    const into = b.side === "param" ? "param" : "in";
    const text = `${a.text} cannot feed ${b.text}`;
    const sides = { from: sideOfEnd(a), to: sideOfEnd(b) };
    const earlier = wired.get(b.text);
    if (earlier) return report.error(at, "S112", `${b.text} is already wired (line ${report.line(earlier)}); ${into === "param" ? "a param" : "an input"} takes one wire`, "remove one of the two wires", sides);
    if (into === "param") {
      wired.set(b.text, at);
      const problems = pa === pb ? [] : paramWireProblems(pa.ports.out[a.name], /** @type {any} */ ({ part: pb.name, name: b.name, seam: paramSeam(pb.params[b.name]) ?? undefined }), a.text);
      for (const p of problems) report.error(at, p.code, `${text}: ${p.message}`, p.fix, sides);
      wires.push({ from: a, to: b, into, at, convert: [], rename: {}, set: {}, delay: false, overflow: null, dropped: [], fill: {}, ok: problems.length === 0 });
      return;
    }
    if (pa === pb) return report.error(at, "S114", `${a.text} is wired to ${b.text}, an input of its own part; a cycle inside a part is the ${pa.dialectName} Dialect's business`, "wire an output of one part to an input of another", sides);
    wired.set(b.text, at);
    const po = pa.ports.out[a.name], pi = pb.ports.in[b.name];
    if (opts.overflow && pi.seam.kind !== "event") return report.error(at, "S102", `.wire(${a.text}, ${b.text}, { overflow: "${opts.overflow}" }): ${b.text} is a value input, which reads the latest value; overflow is for an Event wire`, "remove overflow", sides);
    /** @type {Wire} */
    const wire = { from: a, to: b, into, ...(auto ? { auto: /** @type {const} */ (true) } : {}), at, convert: [], rename: opts.rename, set: opts.set, delay: opts.delay, overflow: opts.overflow, dropped: [], fill: {}, ok: true };
    wires.push(wire);
    const refuse = (/** @type {Array<{ code: string, message: string, fix: string }>} */ problems) => {
      for (const p of problems) report.error(at, p.code, `${text}: ${p.message}`, p.fix, sides);
      wire.ok = false;
    };
    const renamed = applyRename(po.seam, pi.seam, opts.rename);
    if (renamed.problems.length) return refuse(renamed.problems.map((p) => ({ code: "S205", ...p })));
    // a wire constant's fields are the workbench's, so the producer is compared with the rest of the consumer's record
    const fixed = applySet(renamed.seam, pi.seam, opts.set);
    if (fixed.problems.length) return refuse(fixed.problems);
    const cmp = compareSeams(renamed.seam, fixed.seam);
    wire.dropped = cmp.dropped;
    wire.fill = cmp.filled;
    if (cmp.problems.length) wire.ok = false;
    for (const p of cmp.problems) report.error(at, p.code, `${text}: ${p.message}`, fixFor(p.code, po.seamText, pi.seamText), sides);
    // whose frames the producer's seam names: its own, but a record Control's are its part's
    const fp = a.framed ?? pa;
    /** A tagged leaf plans when a frame path joins its frames (and a quantity's path scales its axes alike): the test S251 and S254 apply below. @param {{ from: string, to: string, kind: string }} leaf */
    const plans = (leaf) => { const path = graph.path(node(fp, leaf.from), node(pb, leaf.to)); return !!path && (leaf.kind !== "quantity" || uniform(path.edge)); };
    // the wire builds, so say what it will do; a field of the same kind is no evidence of the same meaning (a running
    // total is not a per-event amount, r2GURg), so a constant and a rename are offered alike
    for (const m of maskedRenames(renamed.seam, fixed.seam, cmp, plans)) {
      const call = `.wire(${a.text}, ${b.text}, `;
      report.warn(at, "S206", `${a.text} → ${b.text}: the wire drops ${m.from}, which ${b.text} does not take, and gives ${m.to} its default (${m.to}: ${m.type} = ${printValue(/** @type {any} */ (cmp.filled[m.to]))}) in every record; ${m.from} is a field of the same kind, which may or may not mean the same`, `if ${m.to} should be a fixed value, set it: ${call}{ set: { ${m.to}: <value> } }); only if ${m.from} means what ${m.to} does, rename it: ${call}{ rename: { ${m.from}: "${m.to}" } }); if the default is intended, say so: ${call}{ set: { ${m.to}: ${printValue(/** @type {any} */ (cmp.filled[m.to]))} } })`, sides);
    }
    for (const leaf of cmp.tagged) {
      const fromId = node(fp, leaf.from), toId = node(pb, leaf.to);
      // a record Control wired to its own part: one frame, nothing to convert
      if (a.framed && fromId === toId) continue;
      const path = graph.path(fromId, toId);
      const field = leaf.field ? `the field '${leaf.field}'` : "the value";
      const kind = leaf.kind === "quantity" ? "a quantity" : `a ${leaf.kind}`;
      if (!path) {
        wire.ok = false;
        if (refusedPairs.has(`${fromId}|${toId}`)) continue;
        const da = graph.nodes.get(fromId), db = graph.nodes.get(toId);
        const said = `${text}: ${field} is ${kind} in ${frameName(fromId)}`;
        if (da !== db) report.error(at, "S251", `${said} (${da} dims); ${b.name} takes ${kind} in ${frameName(toId)} (${db} dims), and no edge joins frames of different dims`, `wire an output measured in a frame of ${db} dims, or an input that takes one of ${da}; an .edge cannot join these two`, sides);
        else if (leaf.from === SECONDS || leaf.to === SECONDS) report.error(at, "S251", `${said}; ${b.name} takes ${kind} in ${frameName(toId)}, and no frame path joins them`, `the kit's s relates to no package frame (an .edge cannot name it, nor can a Dialect's edges); wire ports measured in s on both sides, or have ${leaf.from === SECONDS ? pb.name : pa.name} measure its time in s`, sides);
        else {
          const ea = fp.extents[leaf.from], eb = pb.extents[leaf.to];
          // one .edge carries every leaf between the two frames, so a quantity among them rules for all
          const quantity = cmp.tagged.some((l) => l.kind === "quantity" && l.from === leaf.from && l.to === leaf.to);
          const stretches = !quantity || !ea || !eb || uniform(stretchEdge(ea, eb));
          report.error(at, "S251", `${said}; ${b.name} takes ${kind} in ${frameName(toId)}, and no frame path joins them`, noPathFix(`${fp.name}.frame.${leaf.from}`, `${pb.name}.frame.${leaf.to}`, !!(ea && eb), false, stretches), sides);
        }
        continue;
      }
      if (leaf.kind === "quantity" && !uniform(path.edge)) {
        wire.ok = false;
        report.error(at, "S254", `${text}: ${field} is a quantity (a length) in ${frameName(fromId)}, and the path to ${frameName(toId)} scales its axes differently (${edgeText(path.edge)}): ${pathText(path)}`, "relate the frames with one scale for every axis (or a flip), or offer the value as a vector", sides);
        continue;
      }
      const converted = /** @type {Conversion["kind"]} */ (leaf.kind);
      const conv = { field: leaf.field, kind: converted, ...(leaf.rate ? { rate: /** @type {const} */ (true) } : {}), from: frameName(fromId), to: frameName(toId), fromId, toId, ...planOf(converted, path.edge) };
      wire.convert.push({ ...conv, text: convertText({ ...conv, edge: path.edge }) + notesOf(path) });
    }
  }
  return { wires, join };
}

/**
 * Each producer field a wire drops that could stand in for a consumer field the wire fills with a default: the seams
 * compare clean field to field, so a rename was likely forgotten. Top-level record fields only, which is where a
 * default can be. A rename is offered only when it would plan: `plans` says whether a tagged leaf has a frame path.
 * @param {any} from @param {any} to @param {{ dropped: string[], filled: Record<string, unknown> }} cmp @param {(leaf: any) => boolean} plans
 * @returns {Array<{ from: string, to: string, type: string }>}
 */
function maskedRenames(from, to, cmp, plans) {
  const rec = (/** @type {any} */ s) => (s.kind === "event" ? s.of : s);
  const a = rec(from), b = rec(to);
  if (a.kind !== "record" || b.kind !== "record") return [];
  /** @type {Array<{ from: string, to: string, type: string }>} */
  const found = [];
  for (const d of cmp.dropped) {
    if (!Object.hasOwn(a.fields, d)) continue;
    for (const f of Object.keys(cmp.filled)) {
      if (Object.hasOwn(a.fields, f) || !Object.hasOwn(b.fields, f)) continue;
      const pair = compareSeams(a.fields[d], b.fields[f]);
      if (pair.problems.length === 0 && pair.tagged.every(plans)) found.push({ from: d, to: f, type: printSeam(/** @type {Seam} */ (b.fields[f])) });
    }
  }
  return found;
}

/** @param {string} code @param {string} a @param {string} b */
function fixFor(code, a, b) {
  switch (code) {
    case "S201": case "S202": return `wire an output whose seam is ${b}, or an input that takes ${a}; a wire may rename record fields ({ rename: { from: "to" } }) but does not transform values`;
    case "S203": return `wire an output whose strings the input accepts (${b})`;
    case "S204": return "wire an output whose list fits the input's max";
    case "S252": return "both sides tagged with a frame, or both untagged; the kit cannot guess a frame";
    case "S255": return "a point feeds a point and a vector a vector";
    default: return "";
  }
}
