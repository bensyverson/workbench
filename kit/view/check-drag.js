// The render check of a view's drags (project/2026-11-30-view-drag-draft.md, "The check"). For each handle in a
// markup, every record the shell could send is made as the shell makes it (drag.js) and asked of the host's judge, as
// check.js does for every other gesture: each target, each phase, and for a point the frame's corners and center. It
// cannot see layout, so it cannot tell that a target can be reached.

import { needsTarget, dragRecord, fits, canonicalText, DRAG_PHASES } from "./drag.js";
import { showValue } from "./judge.js";
import { isBox } from "./land.js";

/** @typedef {import("./gestures.js").DragGesture} Drag */
/** @typedef {import("./drag.js").RecordSchema} RecordSchema */
/** @typedef {(code: string, key: string, message: string, fix: string, severity?: "error" | "warning") => void} Add */

/** The most records one view's drags are judged on at once; past it a sample is. */
export const DRAG_RECORD_CAP = 2000;

/** @param {string[]} names */
const listed = (names) => (names.length ? names.join(", ") : "none");

/** The frame's corners and center. @param {{ min: number[], max: number[] }} e */
const pointsOf = (e) => [[e.min[0], e.min[1]], [e.min[0], e.max[1]], [e.max[0], e.min[1]], [e.max[0], e.max[1]], [(e.min[0] + e.max[0]) / 2, (e.min[1] + e.max[1]) / 2]];

/** The values of a list, each once. @template T @param {T[]} xs @param {(x: T) => unknown} by @returns {T[]} */
const once = (xs, by) => [...new Map(xs.map((x) => [canonicalText(by(x)), x])).values()];

/**
 * A step that visits every index of `total` once, far from its start each time, so that a sample's first picks are
 * spread over handles, targets and phases alike.
 * @param {number} total
 */
function stride(total) {
  const gcd = (/** @type {number} */ a, /** @type {number} */ b) => { while (b) [a, b] = [b, a % b]; return a; };
  let step = Math.max(1, Math.floor(total * 0.6180339887));
  while (gcd(step, total) !== 1) step++;
  return step;
}

/**
 * Checks the drags and targets of one markup.
 * @param {{
 *   view: string, drags: Drag[], overs: Array<{ node: import("./markup.js").MarkupNode, value: Record<string, unknown> }>,
 *   controls: Record<string, string[]>, records: Record<string, RecordSchema>, extent: unknown,
 *   judge: import("./judge.js").ViewJudge, add: Add, hint: (name: string, names: string[]) => string,
 * }} o  `add` lists a problem once by its code and key; `hint` is "Did you mean"
 */
export function checkDrags(o) {
  const { view, controls, records, add } = o;
  const names = Object.keys(records);
  const allFields = [...new Set(names.flatMap((n) => records[n].fields))];
  for (const { value } of o.overs) {
    const stray = Object.keys(value).filter((f) => !allFields.includes(f));
    if (!names.length) add("W005", "wb-over", `${view}: wb-over names a drag's target, and the part declares no record Control a drag could send`, 'declare one: controls: { <input>: { kind: "record" } }');
    else for (const f of stray) add("W005", `over ${f}`, `${view}: wb-over has the field '${f}', which no record Control's record has.${o.hint(f, allFields)} Their fields: ${listed(allFields)}`, "name only fields of the record a drag sends");
    // each field is some record's, and a drag takes a target only when its one record has them all
    if (names.length && !stray.length && !names.some((n) => fits(value, records[n]))) {
      const fields = Object.keys(value).map((f) => `'${f}'`).join(", ");
      add("W005", `over mixed ${fields}`, `${view}: wb-over has the fields ${fields}, which no one record Control's record has together, so it fits no drag. ${names.map((n) => `${n}: ${listed(records[n].fields)}`).join("; ")}`, "name only fields of one drag's record, with a wb-over on an element of its own for each kind of drag");
    }
  }

  /** Every record the markup's drags can send, each with its handle. @type {Array<{ g: Drag, value: Record<string, unknown>, phase: "preview" | "commit" }>} */
  const sends = [];
  const overValues = once(o.overs.map((x) => x.value), (v) => v);
  for (const g of once(o.drags, (d) => [d.control, d.value, d.point, d.phase])) {
    const where = `${view}: <${g.node.tag} wb-drag="${g.control}">`;
    if (!Object.hasOwn(controls, g.control)) { add("W005", `drag ${g.control}`, `${view}: wb-drag="${g.control}" names no Control of the part.${o.hint(g.control, names)} Its record Controls: ${listed(names)}`, 'name a record Control the UI declares (controls: { <input>: { kind: "record" } })'); continue; }
    const schema = records[g.control];
    if (!schema) { add("W005", `drag ${g.control}`, `${view}: wb-drag="${g.control}" names a Control that is no record Control, and a drag sends only a record Control`, `declare it kind: "record", or send it by another gesture`); continue; }
    const named = [...Object.keys(g.value).map((f) => /** @type {const} */ (["wb-value", f])), ...(g.point === null ? [] : [/** @type {const} */ (["wb-point", g.point])]), ...(g.phase === null ? [] : [/** @type {const} */ (["wb-phase", g.phase])])];
    const lacked = named.filter(([, f]) => !schema.fields.includes(f));
    for (const [attr, f] of lacked) add("W005", `drag field ${g.control}.${f}`, `${where}: ${attr}${attr === "wb-value" ? ` has the field '${f}'` : `="${f}" names a field`}, which is no field of the record.${o.hint(f, schema.fields)} Its fields: ${listed(schema.fields)}`, "name a field of the record");
    if (lacked.length) continue;
    if (g.point !== null && !isBox(o.extent)) { add("W007", `point ${g.control}`, `${where}: wb-point is a point of the view's frame, and this view has no frame`, 'give the view a frame (views: { <view>: { …, frame: "<frame>" } }), or say where with wb-over'); continue; }

    const own = named.map(([, f]) => f);
    const fitting = overValues.filter((v) => fits(v, schema));
    const clean = fitting.filter((v) => {
      const twice = Object.keys(v).find((f) => own.includes(f));
      if (twice === undefined) return true;
      add("W007", `twice ${g.control}.${twice}`, `${where}: the field '${twice}' is named twice, by the handle and by a wb-over`, "give the handle and the target different fields of the record");
      return false;
    });
    if (clean.length < fitting.length) continue;
    const need = needsTarget(g, schema, fitting);
    const missing = (/** @type {Record<string, unknown>} */ over) => schema.required.filter((f) => !own.includes(f) && !Object.hasOwn(over, f));
    if (need && !fitting.some((v) => missing(v).length === 0)) {
      const left = missing(Object.assign({}, ...fitting));
      add("W012", `never ${g.control}`, `${where} needs a target, and no wb-over in the markup completes its record, so it can never send${left.length ? `: ${left.map((f) => `'${f}'`).join(", ")} ${left.length === 1 ? "has" : "have"} no default, and neither the handle nor a target gives ${left.length === 1 ? "it" : "them"}` : ""}`,
        `draw a target that gives the rest, wb-over='{"<field>": <value>}', or give the field a default in the input's seam`);
      continue;
    }
    const targets = need ? fitting : [null, ...fitting];
    const points = g.point === null ? [null] : pointsOf(/** @type {{ min: number[], max: number[] }} */ (o.extent));
    const phases = g.phase === null ? [DRAG_PHASES.commit] : [DRAG_PHASES.preview, DRAG_PHASES.commit, DRAG_PHASES.cancel, ...(need ? [DRAG_PHASES.outside] : [])];
    for (const over of targets) for (const point of points) for (const phase of phases) {
      sends.push({ g, value: dragRecord(g, over, point, phase), phase: phase === "preview" || phase === "outside" ? "preview" : "commit" });
    }
  }

  const total = sends.length;
  const judged = total > DRAG_RECORD_CAP ? Array.from({ length: DRAG_RECORD_CAP }, (_, i) => sends[(i * stride(total)) % total]) : sends;
  if (total > judged.length) add("W013", "sample", `${view}'s drags can send ${total} records, above ${DRAG_RECORD_CAP}, so the check judged a sample of ${DRAG_RECORD_CAP} and left ${total - DRAG_RECORD_CAP} unjudged`, "fewer handles or targets in one view would be judged whole; a record the host refuses is still refused when it is sent", "warning");
  /** The records refused, by input and code: one diagnostic each. @type {Map<string, { g: Drag, value: unknown, no: { code: string, message: string, fix?: string }, count: number }>} */
  const refused = new Map();
  for (const s of judged) {
    const [no] = o.judge("wb-control", { control: s.g.control, value: s.value, phase: s.phase });
    if (!no) continue;
    const key = `${s.g.control} ${no.code}`;
    const had = refused.get(key);
    if (had) had.count++; else refused.set(key, { g: s.g, value: s.value, no, count: 1 });
  }
  for (const [key, r] of refused) {
    const of = judged.filter((s) => s.g.control === r.g.control).length;
    add("W009", `drag ${key}`, `${view}: <${r.g.node.tag} wb-drag="${r.g.control}"> can send ${showValue(r.value)}, which the host refuses: ${r.no.code} ${r.no.message}${r.count > 1 ? ` (and ${r.count - 1} more of the ${of} records it can send)` : ""}`,
      r.no.fix ?? "send a record the input takes: every field with no default, each of its type, from wb-value, wb-over, wb-point and wb-phase (the phase field an enum of 'preview' | 'commit' | 'cancel' | 'outside')");
  }
}
