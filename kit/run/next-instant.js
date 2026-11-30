// The run's next instant: a clocked part's (instants.js), or, while no clocked part runs, the instant at 0 and then
// the stamp of the next logged input that reaches a demand part, found by a scan the run remembers.

import { q, cmp } from "../define/rational.js";
import { clockOf } from "../define/runtime.js";
import { PAGE } from "../workbench/page.js";
import { partKey } from "../build/index.js";
import { running, nextInstant as instantAfter, awaitingFrame as waitsOnFrame } from "./instants.js";

/** @import { Part } from "./part.js" */
/** @import { Wire } from "./wires.js" */
/** @import { Entry } from "./log.js" */
/** @import { Place } from "./instants.js" */
/** @import { RunState } from "./scheduler.js" */

/**
 * @param {object} deps
 * @param {RunState} deps.s @param {Place} deps.at @param {Part[]} deps.parts @param {Entry[]} deps.inputs  the log
 * @param {Map<string, Part>} deps.byName @param {Wire[]} deps.wires @param {boolean} deps.hasPage
 */
export function createNextInstant({ s, at, parts, inputs, byName, wires, hasPage }) {
  const awaitingFrame = () => waitsOnFrame(parts, at);
  /**
   * The next instant: a clocked part's, or, while no clocked part is running (a run of demand parts, such as a package
   * played or tested alone), 0 when no instant has run (issue EVZck1), then the stamp of the next logged input that
   * reaches a demand part (Ben, 2026-11-27, issue qsEYlW). Beside a running clocked part an input makes none: its demand parts step at that part's instants, which
   * is what the workbench check's S116 sized their queues by. Read from the log and the parts alone, so a replay and a rewind
   * make the same instants. Only the log before position `end` is read: all of it, or, to apply the log, through the
   * next input (`s.cursor + 1`), so that what one input made of the parts is what the next is asked of, as in a run
   * that was given each input after the one before it had applied.
   * @param {number} [end]
   */
  const nextInstant = (end = inputs.length) => {
    const T = instantAfter(parts, at);
    if (T || awaitingFrame()) return T;
    // a run that has made no instant and has no clocked part running makes one at 0, at which every running demand
    // part steps once (Ben, 2026-11-29, issue EVZck1); it is made once, as lastT stands after it. It is never made
    // late: once an input stamped after 0 has been applied (the floor), a part that input restarted makes none, or
    // an instant stamped 0 would hold what that input did, and a rewind before the input would stand on it
    if (at.lastT === null && !(at.floor && cmp(at.floor, q(0)) > 0) && parts.some(onDemand)) return q(0);
    const mark = demandMark();
    // what an earlier look passed over it passes over again while the parts and the log before it stand, so a run
    // replaying a long log looks at each input about once (issue AxQH2A: from the cursor every time, it was quadratic)
    let k = scan.mark === mark ? Math.max(scan.pos, s.cursor) : s.cursor;
    const stop = Math.min(end, inputs.length);
    for (; k < stop; k++) {
      // one stamped at the last instant (logged behind a param wire's input) is applied ahead of the next
      if (at.lastT && cmp(inputs[k].T, at.lastT) <= 0) continue;
      if (reachesDemand(inputs[k])) break;
    }
    scan = { pos: k, mark };
    return k < stop ? inputs[k].T : null;
  };
  /**
   * Where nextInstant's last look stopped: each input from the cursor to `pos` reaches no demand part while the parts
   * stand as `mark` (demandMark) says, or is stamped at or before the last instant, which only moves on. An input
   * logged before `pos` moves it back (insert); a rewind, which moves the last instant back, clears it.
   */
  let scan = { pos: 0, mark: "" };
  /** What reachesDemand reads of the parts: each one's clock kind and whether it runs. */
  const demandMark = () => parts.map((p) => `${p.clock.kind}${running(p) ? 1 : 0}`).join();
  /** @param {Part | undefined} p */
  const onDemand = (p) => !!p && running(p) && p.clock.kind === "demand";
  /**
   * Whether an outside input reaches a running demand part at its stamp: an in input to it, a page Control
   * wired to it undelayed, a param input to it (a Grip's preview), or a rebuild of it (a Grip's commit on an argument;
   * by the new record's clock too). A rebuild whose content key is the one in force restarts nothing, so it reaches
   * only a part still running: a same-key rebuild of a stopped part makes no empty instant (issue 9gOw7t). A param
   * wire's input is the run's own, made after an instant. @param {Entry} e
   */
  function reachesDemand(e) {
    if (e.kind === "control") return e.part === PAGE && hasPage && wires.some((w) => w.fromPage && w.from.port === e.name && !w.delay && onDemand(byName.get(w.to.part)));
    const p = byName.get(e.part ?? "");
    if (!p) return false;
    if (e.kind === "in") return onDemand(p);
    if (e.kind === "param") return !e.wire && onDemand(p);
    if (e.kind === "rebuild") {
      if (onDemand(p)) return true;
      const c = clockOf(p.runtime, /** @type {Record<string, any>} */ (e.record));
      if (p.clock.kind !== "demand" && !(c.ok && c.clock.kind === "demand")) return false;
      // a new record with the key in force restarts nothing (rebuild's early return), so nothing would step
      const content = e.package && e.package.content !== undefined ? e.package.content : p.content;
      // a record no key can be made of (a cycle, a bigint) is a rebuild that fails as it applies (trialBuild), not a throw here
      try { return partKey({ package: content, record: /** @type {Record<string, any>} */ (e.record) }) !== p.key; } catch { return true; }
    }
    return false;
  }

  return {
    nextInstant, awaitingFrame,
    /** An input was logged at position `i`: one before where the last look stopped moves it back. @param {number} i */
    moved(i) { if (i < scan.pos) scan.pos = i; },
    /** Forgets the last look (a rewind, which moves the last instant back). */
    reset() { scan = { pos: 0, mark: "" }; },
    save: () => ({ ...scan }),
    /** @param {{ pos: number, mark: string }} saved */
    restore(saved) { scan = { ...saved }; },
  };
}
