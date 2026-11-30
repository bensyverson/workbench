// The fuzzer's events for a record Control (kit/view's drag.js). A record's fields are the input's own, so nothing
// but a view's markup says what to put in them: the clicks and drags its render views declare on the snapshot they
// would now be handed. A drag picks a handle, then targets or points, and ends in a commit or a cancel, with previews
// (and `outside`) on the way when the handle asks for phases.

import { renderViews } from "./view-check.js";
import { parseMarkup, gesturesOf, normalizeAttrs, land, dragRecord, needsTarget, oversFor, fits, framedPoint, recordSchemas } from "../../view/index.js";

/** @typedef {{ record: Record<string, unknown>, phase: "preview" | "commit", what: string }} Send */
/**
 * A click's record, or a drag's handle with the targets, frame and record fields it would find.
 * @typedef {{ click?: Record<string, unknown>, g?: import("../../view/gestures.js").DragGesture, overs: Array<Record<string, unknown>>, nodes: Array<import("../../view/markup.js").MarkupNode | string>, extent: { min: number[], max: number[] } | null, schema: import("../../view/drag.js").RecordSchema | undefined }} Declared
 */
/** @typedef {{ u: () => number, int: (n: number) => number, pick: <T>(xs: readonly T[]) => T }} Draws */

/**
 * The clicks and drags the part's render views declare now for one record Control.
 * @param {any} loaded @param {any} session @param {Record<string, (snapshot: any) => unknown>} renders @param {string} part @param {string} control
 */
function declaredNow(loaded, session, renders, part, control) {
  /** @type {Declared[]} */
  const found = [];
  for (const v of renderViews(loaded)) {
    if (v.part !== part || !Object.hasOwn(renders, v.key)) continue;
    const snapshot = session.viewSnapshot(v.part, v.view);
    if (!snapshot) continue;
    /** @type {unknown} */
    let text;
    // a render that throws is the render check's to say (W001)
    try { text = renders[v.key](snapshot); } catch { continue; }
    const parsed = typeof text === "string" ? parseMarkup(text) : null;
    if (!parsed?.ok) continue;
    const { gestures, drags, overs } = gesturesOf(parsed.nodes);
    const extent = snapshot.frame?.extent ?? null;
    // the tree the page holds, which says what holds what
    const here = { overs: overs.map((x) => x.value), nodes: land(normalizeAttrs(parsed.nodes), extent).nodes, extent, schema: recordSchemas(v.ui)[control] };
    for (const g of gestures) if (g.kind === "send" && g.event === "wb-control" && g.name === control) found.push({ ...here, click: /** @type {Record<string, unknown>} */ (g.value) });
    for (const g of drags) if (g.control === control) found.push({ ...here, g });
  }
  return found;
}

/**
 * The sends of one click or one drag, in order; empty when the markup declares none that can send.
 * @param {any} loaded @param {any} session @param {Record<string, (snapshot: any) => unknown>} renders @param {string} part @param {string} control @param {Draws} r
 * @returns {Send[]}
 */
export function recordSends(loaded, session, renders, part, control, r) {
  const found = declaredNow(loaded, session, renders, part, control);
  if (!found.length) return [];
  // by kind first: a view of many handles would otherwise hardly ever click, or hardly ever drag
  const clicks = found.filter((x) => x.click), drags = found.filter((x) => x.g);
  const { click, g, overs, nodes, extent, schema } = r.pick(clicks.length && (!drags.length || r.u() < 0.25) ? clicks : drags);
  if (click) return [{ record: click, phase: "commit", what: `click ${control}` }];
  if (!g) return [];
  const fitting = oversFor(nodes, g).filter((o) => fits(o, schema));
  const need = needsTarget(g, schema, overs);
  const targets = need ? fitting : [null, ...fitting];
  if (!targets.length || (g.point !== null && !extent)) return [];
  /** A point in the frame, or held there from a little outside it. */
  const point = () => {
    if (g.point === null) return null;
    const box = /** @type {{ min: number[], max: number[] }} */ (extent);
    const to = [0, 1].map((i) => box.min[i] + (r.u() * 1.2 - 0.1) * (box.max[i] - box.min[i]));
    return framedPoint(null, to, to, box);
  };
  /** @param {import("../../view/drag.js").DragPhase} phase @returns {Send} */
  const at = (phase) => ({ record: dragRecord(g, r.pick(targets), point(), phase), phase: phase === "preview" ? "preview" : "commit", what: `${phase === "commit" ? "release" : "drag"} ${control}` });
  // without wb-phase one record at the release, and a cancel sends nothing
  if (g.phase === null) return r.u() < 0.15 ? [] : [at("commit")];
  /** @type {Send[]} */
  const sends = [];
  /** @param {import("../../view/drag.js").DragPhase} phase @param {Send} last @returns {Send} */
  const again = (phase, last) => ({ record: { ...last.record, [/** @type {string} */ (g.phase)]: phase }, phase: phase === "outside" ? "preview" : "commit", what: `${phase} ${control}` });
  for (let i = r.int(4); i > 0; i--) {
    sends.push(at("preview"));
    if (need && r.u() < 0.2) sends.push(again("outside", sends[sends.length - 1]));
  }
  const last = sends[sends.length - 1];
  sends.push(last && r.u() < 0.2 ? again("cancel", last) : at("commit"));
  return sends;
}
