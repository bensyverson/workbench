// What a run keeps of itself between instants, and puts back: every part's own fields, each wire's queue and counts,
// the lengths of what only grows, and the memos a replay must find as it left them. A rewind restores one of these.

import { restoreGlobals, PART_FIELDS } from "./part.js";

/** @import { Part } from "./part.js" */
/** @import { Wire } from "./wires.js" */
/** @import { Place } from "./instants.js" */
/** @import { RunState } from "./scheduler.js" */

/**
 * @param {object} deps
 * @param {RunState} deps.s @param {Place} deps.at @param {Part[]} deps.parts @param {Wire[]} deps.wires
 * @param {Map<string, Wire>} deps.wireTo
 * @param {unknown[]} deps.hashes @param {unknown[]} deps.builds @param {unknown[]} deps.diagnostics
 * @param {ReturnType<typeof import("./outside.js").createTaps>} deps.taps
 * @param {ReturnType<typeof import("./delivery.js").createDelivery>} deps.delivery
 * @param {ReturnType<typeof import("./param-wires.js").createParamFeed>} deps.params
 * @param {ReturnType<typeof import("./replan.js").createPlanner>} deps.planner
 * @param {ReturnType<typeof import("./frames.js").createSlowdown>} deps.slowdown
 */
export function createCheckpoints({ s, at, parts, wires, wireTo, hashes, builds, diagnostics, taps, delivery, params, planner, slowdown }) {
  /** @type {any[]} */
  const list = [];

  /**
   * The run's place just after the instant `at.lastT` (the start when null). It holds no `now`: an input stamped behind
   * run.T can make an instant while run.T stands later (a demand part's, or a restarted part's), and a run of the same
   * log in one go stands at that instant there, so a rewind restores run.T to it (issue P3fj7k).
   */
  const snapshot = () => ({
    T: at.lastT, cursor: s.cursor, revision: s.revision, edited: s.edited,
    parts: parts.map((p) => Object.fromEntries(PART_FIELDS.map((f) => [f, f === "rng" ? [...p.rng] : p[f]]))),
    wires: wires.map((w) => ({ queue: [...w.queue], drops: w.drops, stopDrops: w.stopDrops, overflowDrops: w.overflowDrops, carried: w.carried })),
    lens: { hashes: hashes.length, builds: builds.length, diagnostics: diagnostics.length }, taps: taps.save(),
    ...delivery.save(), ...params.save(), plan: planner.save(),
    floor: at.floor, ...slowdown.save(),
  });

  /** Puts a snapshot back. The log and run.T are the caller's. @param {any} cp */
  function restore(cp) {
    parts.forEach((p, j) => Object.assign(p, cp.parts[j], { rng: [...cp.parts[j].rng] }));
    parts.forEach(restoreGlobals);
    // a queue made since (a member a rebuild added) goes
    for (const w of wires.splice(cp.wires.length)) wireTo.delete(`${w.to.part}.${w.to.port}`);
    wires.forEach((w, j) => Object.assign(w, cp.wires[j], { queue: [...cp.wires[j].queue] }));
    hashes.length = cp.lens.hashes; builds.length = cp.lens.builds; diagnostics.length = cp.lens.diagnostics;
    delivery.restore(cp);
    taps.restore(cp.taps);
    params.restore(cp);
    planner.restore(cp.plan);
    slowdown.restore(cp);
    at.floor = cp.floor; at.lastT = cp.T;
    s.cursor = cp.cursor; s.revision = cp.revision; s.edited = cp.edited;
  }

  return { list, snapshot, restore, take: () => { list.push(snapshot()); } };
}
