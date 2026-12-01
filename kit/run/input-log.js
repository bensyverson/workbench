// The ordered input log as a run adds to it: an input's place by its stamp, and what is refused before it is added.
// The checks that read a part's params and builds are the param judge's (param-judge.js).

import { cmp, qText } from "../define/rational.js";
import { PAGE } from "../workbench/page.js";
import { RunError } from "./codes.js";
import { checkedIn } from "./outside.js";
import { checkedControl } from "./control-input.js";
import { takesFrames } from "./clock.js";

/** @import { Part } from "./part.js" */
/** @import { Entry } from "./log.js" */
/** @import { Place } from "./instants.js" */
/** @import { RunState } from "./scheduler.js" */

/**
 * @param {object} deps
 * @param {RunState} deps.s @param {Place} deps.at @param {Part[]} deps.parts @param {Map<string, Part>} deps.byName
 * @param {Entry[]} deps.inputs  the log, which this adds to
 * @param {Set<string>} deps.fed  the inputs a wire feeds, "<part>.<input>"
 * @param {boolean} deps.hasPage @param {Record<string, any>} deps.pageControls @param {Map<string, any>} deps.controlSeams
 * @param {import("../workbench/clock.js").ClockSource} deps.clockSource
 * @param {import("./frames.js").FrameLog} deps.frameLog
 * @param {ReturnType<typeof import("./param-judge.js").createParamJudge>} deps.judge
 * @param {{ moved: (i: number) => void, reset: () => void }} deps.scan  the next-instant scan, which an input logged before it moves back
 */
export function createInputLog({ s, at, parts, byName, inputs, fed, hasPage, pageControls, controlSeams, clockSource, frameLog, judge, scan }) {
  /**
   * An input's place in the log, in stamp order (after every entry with the same or an earlier stamp), and the entry the
   * log would hold, or throws what it is refused for before the param judge is asked. Nothing changes.
   * @param {Entry} e @returns {{ entry: Entry, position: number }}
   */
  function place(e) {
    let i = inputs.length;
    while (i > 0 && cmp(inputs[i - 1].T, e.T) > 0) i--;
    if (i < s.cursor) {
      const { lastT } = at;
      if (lastT && cmp(e.T, lastT) <= 0) throw new Error(`an input stamped ${qText(e.T)} would change instants already run (the last ran at ${qText(lastT)})`);
      throw new Error(`an input stamped ${qText(e.T)} comes before one already applied, at ${qText(inputs[s.cursor - 1].T)} (the run is at ${qText(s.now)})`);
    }
    if (e.kind === "frame" && !takesFrames(clockSource)) throw new RunError([{ code: "N016", message: `a frame input at ${qText(e.T)}, and the composed record's clock is "none": no display drives this run, which steps only when a control, in, param or rebuild input arrives, so it is not logged and the run is unchanged` }]);
    if (e.kind === "in" && byName.has(e.part ?? "")) {
      // the log holds its own copy; what does not fit, or has no queue to go to, is refused before it is logged
      const p = /** @type {Part} */ (byName.get(/** @type {string} */ (e.part)));
      e = checkedIn(e, p, fed, qText, (family, member) => judge.memberLater(p, i, family, member));
    } else if (e.kind === "control" && e.part === PAGE && hasPage) {
      // the log holds its own copy, checked as it is copied (control-input.js): the Control, its seam, its declared range
      e = checkedControl(e, pageControls, controlSeams, qText);
    } else if (e.kind === "control" && byName.has(e.part ?? "")) {
      throw new RunError([{ code: "N011", part: e.part, message: `a control input at ${qText(e.T)} names the part '${e.part}': only the built-in page takes control inputs, and a part takes a control as an Event input with that control's seam (an in input, or a wire from page.out.${e.name}), so it is not logged and the run is unchanged` }]);
    } else if (e.kind !== "frame" && !byName.has(e.part ?? "")) {
      throw new RunError([{ code: "N009", message: `an input names no part '${e.part}': the parts are ${parts.map((x) => x.name).join(", ")}; a ${e.kind} input at ${qText(e.T)}, so it is not logged and the run is unchanged` }]);
    }
    return { entry: e, position: i };
  }

  /**
   * Adds an input to the log, or throws what it is refused for, the param judge's refusal included. `atOnce` says the
   * call moves the run to the stamp as it logs (inputNow).
   * @param {Entry} given @param {boolean} [atOnce]
   */
  function insert(given, atOnce = false) {
    const { entry: e, position: i } = place(given);
    const refused = e.kind === "param" ? judge.refusal(e, i, { atOnce }) : null;
    if (refused) throw refused;
    // whatever a host changed about its build, it put in force by an input: what a question learned no longer stands
    if (e.kind !== "frame") judge.forget();
    inputs.splice(i, 0, e);
    scan.moved(i);
    if (e.kind === "frame") frameLog.add(e.T);
  }

  /**
   * Puts back an input the log held before (the later history, later.js): after every entry with the same or an
   * earlier stamp, judged again only as it applies.
   * @param {Entry} e
   */
  function put(e) {
    let i = inputs.length;
    while (i > 0 && cmp(inputs[i - 1].T, e.T) > 0) i--;
    if (e.kind !== "frame") judge.forget();
    inputs.splice(i, 0, e);
    scan.moved(i);
    if (e.kind === "frame") frameLog.add(e.T);
  }

  /**
   * Takes back out of the log the inputs not yet applied that `which` picks, in log order, in one pass.
   * @param {(e: Entry) => boolean} which @returns {Entry[]}
   */
  function take(which) {
    /** @type {Entry[]} */
    const out = [];
    const rest = inputs.splice(s.cursor);
    frameLog.dropAfter(s.now);
    for (const e of rest) {
      if (which(e)) { out.push(e); continue; }
      inputs.push(e);
      if (e.kind === "frame") frameLog.add(e.T);
    }
    judge.forget();
    scan.reset();
    return out;
  }

  return { place, insert, put, take };
}
