// The later history a rewind kept (`rewind(t, { keepLater: true })`): what a person played after the instant now
// shown, held outside the log, so nothing judges it as waiting and a record of the run replays. The run puts it back
// in the log as it passes each stamp; `dropLater` discards it. It lasts while run.T is before the furthest T the run
// had reached; once there, whatever else it holds (an input logged ahead) is in the log again.

import { cmp } from "../define/rational.js";

/** @import { Q } from "../define/rational.js" */
/** @import { Entry } from "./log.js" */
/** @import { RunState } from "./scheduler.js" */

/**
 * @param {object} deps
 * @param {RunState} deps.s
 * @param {(e: Entry) => void} deps.put  adds an input the log held before, judging nothing
 * @param {(which: (e: Entry) => boolean) => Entry[]} deps.take  takes inputs not yet applied back out
 */
export function createLater({ s, put, take }) {
  /** In stamp order. @type {Entry[]} */
  let held = [];
  /** The furthest T the run had reached. @type {Q | null} */
  let top = null;

  /** The T the history reaches while there is history ahead of run.T, else null. */
  const to = () => (top && cmp(s.now, top) < 0 ? top : null);

  /**
   * Puts in the log what the history holds up to `target`, and all of it when `target` reaches its end or is null.
   * Returns what it put.
   * @param {Q | null} target
   */
  function release(target) {
    const all = !target || !top || cmp(target, top) >= 0;
    let n = 0;
    while (n < held.length && (all || cmp(held[n].T, /** @type {Q} */ (target)) <= 0)) n++;
    const out = held.splice(0, n);
    for (const e of out) put(e);
    return out;
  }

  /** The stamp an input added at the history's end takes: where it ends, or the latest stamp held past that. */
  const end = () => {
    const last = held.at(-1)?.T;
    return /** @type {Q} */ (last && top && cmp(last, top) > 0 ? last : top);
  };

  return {
    to, release, end,
    /** Adds an input at the end of the history, stamped `end()`. @param {Entry} e */
    add(e) { held.push(e); },
    /** Of what `release` put in the log, takes back what the run has not reached. @param {Entry[]} released */
    retake(released) {
      if (!to()) return;
      const mine = new Set(released);
      held = [...take((e) => mine.has(e) && cmp(e.T, s.now) > 0), ...held];
    },
    /**
     * Holds the tail a rewind took off the log, with what is held already, up to `end`: all of it is played again,
     * rebuilds included, but a param wire's inputs, which the instants make again.
     * @param {Entry[]} tail @param {Q} end
     */
    keep(tail, end) {
      held = [...tail.filter((e) => !e.wire), ...held].sort((a, b) => cmp(a.T, b.T));
      top = end;
    },
    drop() { held = []; top = null; },
    /** The history as it stands, for a change that may be taken back (settle.js's attempt). */
    save: () => ({ held: [...held], top }),
    /** @param {{ held: Entry[], top: Q | null }} was */
    restore(was) { held = [...was.held]; top = was.top; },
  };
}
