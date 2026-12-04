// The run as a host holds it: what createRun returns. Everything here reads the run or asks the scheduler's own
// functions to move it; the rules of instants, inputs and rebuilds are theirs.

import { q, cmp, toNumber, qText } from "../define/rational.js";
import { compositionKey, why as buildWhy } from "../build/index.js";
import { inputEntry, slowdowns, afterMs } from "./log.js";
import { keepsTimeline } from "./clock.js";
import { toQ } from "./seconds.js";
import { running } from "./instants.js";
import { framesTo } from "./frames.js";
import { isEvent } from "./members.js";
import { RunError } from "./codes.js";

/** @import { Q } from "../define/rational.js" */
/** @import { Composed } from "../workbench/types.js" */
/** @import { Part } from "./part.js" */
/** @import { Entry } from "./log.js" */
/** @import { Place } from "./instants.js" */
/** @import { RunState } from "./scheduler.js" */

/**
 * @param {object} deps
 * @param {ReturnType<typeof import("./later.js").createLater>} deps.later  the history a rewind kept
 * @param {RunState} deps.s @param {Place} deps.at @param {Part[]} deps.parts @param {Map<string, Part>} deps.byName
 * @param {Composed} deps.composed
 * @param {import("../workbench/clock.js").ClockSource} deps.clockSource
 * @param {{ seed: number, frames: "nominal" | "display", catchUp: Q, params: Record<string, Record<string, unknown>> }} deps.header
 * @param {Entry[]} deps.inputs  the log
 * @param {import("./codes.js").RunDiagnostic[]} deps.diagnostics
 * @param {import("../build/event.js").BuildEvent[]} deps.builds
 * @param {import("./scheduler.js").InstantHash[]} deps.hashes
 * @param {import("./frames.js").FrameLog} deps.frameLog
 * @param {ReturnType<typeof import("./replan.js").createPlanner>} deps.planner
 * @param {ReturnType<typeof import("./delivery.js").createDelivery>} deps.delivery
 * @param {ReturnType<typeof import("./outside.js").createTaps>} deps.taps
 * @param {ReturnType<typeof import("./checkpoints.js").createCheckpoints>} deps.checkpoints
 * @param {ReturnType<typeof import("./next-instant.js").createNextInstant>} deps.scan
 * @param {ReturnType<typeof import("./param-judge.js").createParamJudge>} deps.judge
 * @param {ReturnType<typeof import("./input-log.js").createInputLog>} deps.log
 * @param {ReturnType<typeof import("./settle.js").createSettler>} deps.settler
 * @param {(limit: Q | null) => Q | null} deps.upcoming
 * @param {(T: Q) => { T: string, stepped: string[] }} deps.instant
 * @param {(target: Q) => void} deps.advance
 * @param {ReturnType<typeof import("./param-wires.js").createParamFeed>} deps.paramFeed
 * @param {ReturnType<typeof import("./rebuild.js").createRebuild>["trialBuild"]} deps.trialBuild
 */
export function createRunApi({ later, s, at, parts, byName, composed, clockSource, header, inputs, diagnostics, builds, hashes, frameLog, planner, delivery, taps, checkpoints, scan, judge, log, settler, upcoming, instant, advance, paramFeed, trialBuild }) {
  const { catchUp } = header;
  const { nextInstant } = scan;
  const { insert } = log;

  /** Whether `entry`, put in force at once, is a param input of a part of the run and the run is not settled for it. @param {Entry} entry */
  const behind = (entry) => entry.kind === "param" && byName.has(entry.part ?? "") && !settler.settled(entry.T);

  /**
   * The log's own checks of an input, nothing added: the RunError it would be refused with, or null. A stamp the log
   * cannot take is a plain Error, thrown.
   * @param {Entry} entry @param {{ question?: boolean, atOnce?: boolean }} how @returns {RunError | null}
   */
  function problem(entry, how) {
    try {
      const { entry: held, position } = log.place(entry);
      return held.kind === "param" ? judge.refusal(held, position, how) : null;
    } catch (x) {
      if (x instanceof RunError) return x;
      throw x;
    }
  }

  /** A display run moved by runUntil, not by the driver, logs its frames up to `target` first (frames.js). @param {Q} target */
  function logFrames(target) {
    if (header.frames !== "display") return;
    for (const T of framesTo(frameLog, s.now, target, catchUp)) insert({ kind: "frame", T });
  }

  /**
   * Moves the run to `target`, the later history up to there put in the log first. A display run moved by runUntil
   * (`frames`) logs frames of its own only past where that history ends. @param {Q} target @param {boolean} [frames]
   */
  function moveTo(target, frames = false) {
    const end = later.to();
    later.release(target);
    if (end && cmp(target, end) > 0) advance(end);
    if (frames && (!end || cmp(target, end) > 0)) logFrames(target);
    advance(target);
  }

  /** The stamp an input put in force at once takes: run.T, or the first millisecond after it when an instant already ran there. */
  const atOnceStamp = () => (at.lastT && cmp(s.now, at.lastT) <= 0 ? afterMs(s.now) : s.now);

  /** @param {string} name */
  function mustPart(name) {
    const p = byName.get(name);
    if (!p) throw new Error(`the run has no part '${name}': ${parts.map((x) => x.name).join(", ")}`);
    return p;
  }

  const run = {
    /** The time the run has reached, as a rational. */
    get T() { return s.now; },
    /** The time the run has reached, in seconds. */
    get seconds() { return toNumber(s.now); },
    /** The run's clock source, the composed record's `clock`: "display" or "none" (kit/workbench's CLOCKS). */
    get clock() { return clockSource; },
    /** Whether the run has a timeline: it keeps checkpoints for a rewind, and a host shows a scrubber. False with clock "none" (clock.js's keepsTimeline). */
    get timeline() { return keepsTimeline(clockSource); },
    /**
     * A count that grows when a runUntil, advance, step or rewind moves the run's place, and never at an input: a
     * move of run.T with the count unchanged is an input's (inputNow's stamp), not a jump. A call that leaves the
     * place where it was (a step with nothing due, a seek to the place already reached, a refused argument) is no
     * jump either (issue iIwALj). The real-time driver reads it, so the display keeps its frame cadence across a
     * host's previews and resets its place only after a move.
     */
    get jumps() { return s.jumps; },
    /** The most workbench time one display frame may cover (the real-time driver reads it), as a rational. */
    get catchUp() { return catchUp; },
    /** The last frame at or before the time the run has reached: a display run starts at one at T = 0. */
    get lastFrame() { return frameLog.lastAt(s.now); },
    /** Whether a part steps on frames now. */
    get framed() { return parts.some((p) => p.clock.kind === "frame" && running(p)); },
    /** The composition's revision: bumps when any part's does. */
    get revision() { return s.revision; },
    /** The composition's content key: its parts' keys by identity and its wires (kit/build). */
    get compositionKey() { return compositionKey(Object.fromEntries(parts.map((p) => [p.name, p.key])), composed.wires, composed.show); },
    diagnostics, builds, hashes, checkpoints: checkpoints.list,
    /** The Program's text in force at run.T, as the last applied rebuild that carried one set it (`{ text, edit? }`, frozen); null before any. */
    get edited() { return s.edited; },
    /**
     * The composed record in force: each part's record now and each wire's conversions as last planned (a rebuild
     * plans them again). The record createRun was given is never changed.
     */
    get composed() { return planner.composed(); },
    /** The input log as data: the header a replay needs and every outside input, stamped with T. */
    get log() { return { header: { name: composed.name, seed: header.seed, frames: header.frames, catchUp: qText(catchUp), params: header.params }, inputs: inputs.map((e) => ({ ...e, T: qText(e.T) })) }; },
    /** What a replay compares: the log, each instant's state hashes, the build events; and the T it reached. */
    record() { return { log: run.log, hashes: [...hashes], builds: [...builds], T: qText(s.now) }; },
    /**
     * Why parts rebuilt, as text an agent reads cold (kit/build/why.js): the builds of `part` (every part's when
     * omitted) at or after `since` (seconds, a rational or its text), from the run's own build events and input log.
     * @param {string} [part] @param {number | Q | string} [since]
     */
    why(part, since) {
      if (part !== undefined && !byName.has(part)) throw new Error(`run.why: the workbench has no part '${part}': the parts are ${parts.map((x) => x.name).join(", ")}`);
      return buildWhy(builds, run.log, { part, since: since === undefined ? undefined : qText(toQ(since)) });
    },
    /** The next instant a part is due at, not run; null when none is. */
    nextInstant() { return nextInstant(); },
    /**
     * The T the later history reaches (a rewind with `keepLater`), or null when none is ahead of run.T.
     */
    get later() { return later.to(); },
    /** Discards the later history: what is added from here is the only continuation. */
    dropLater() { later.drop(); },
    /**
     * Adds an input at the end of the later history, stamped there: it plays when the history does and goes with
     * dropLater. False, and nothing is added, when no history is ahead. Refusals are run.input's; a param is judged
     * as it applies. @param {Record<string, any>} e @returns {boolean}
     */
    addLater(e) {
      if (!later.to()) return false;
      later.add(log.place(inputEntry({ ...e, T: later.end() }, toQ)).entry);
      return true;
    },
    /**
     * The next instant, run, and the inputs stamped at it that it made (a param wire's) applied; null when no part has
     * a clock. Inside a later history it plays that history, and one with no instant left runs to its end.
     */
    step() {
      const was = s.now;
      const end = later.to();
      const released = end ? later.release(null) : [];
      const T = upcoming(end);
      const i = T ? instant(T) : null;
      if (i) settler.settleInstant();
      else if (end && cmp(s.now, end) < 0) s.now = end;
      later.retake(released);
      if ((i || end) && cmp(s.now, was) !== 0) s.jumps++;
      return i;
    },
    /**
     * Runs every instant at or before `t` (seconds, or a rational), then applies the inputs stamped by it; a display
     * run with a frame part logs frames up to `t` first. @param {number | Q} t
     */
    runUntil(t) {
      const target = toQ(t);
      const was = s.now;
      moveTo(target, true);
      if (cmp(s.now, was) !== 0) s.jumps++;
      return run;
    },
    /** runUntil from the log alone, logging no frames: what a replay runs. @param {number | Q} t */
    advance(t) {
      const was = s.now;
      moveTo(toQ(t));
      if (cmp(s.now, was) !== 0) s.jumps++;
      return run;
    },
    /**
     * Adds an outside input, stamped with T (by default, the next instant; when none is due yet, T itself or, when T
     * is the last instant run, the first millisecond after it). One stamped at or before T applies at once, as
     * runUntil(T) would apply it. @param {Record<string, any>} e
     */
    input(e) {
      const { lastT } = at;
      const entry = inputEntry({ ...e, T: e.T ?? nextInstant() ?? (lastT && cmp(s.now, lastT) <= 0 ? afterMs(s.now) : s.now) }, toQ);
      if (lastT && cmp(entry.T, lastT) <= 0) throw new Error(`an input stamped ${qText(entry.T)} is not after the last instant run, ${qText(lastT)}`);
      insert(entry);
      if (cmp(entry.T, s.now) <= 0) advance(s.now);
      return entry;
    },
    /**
     * Adds an outside input that takes effect at once: stamped at the run's T, or the first millisecond after it when
     * an instant already ran there, and applied there (an instant due by then runs first), so the run stands at that
     * stamp. A display run waiting on its next frame does not hold it back: what a host puts in force (a rebuild of an
     * edited text, a preview while paused) is in force before the next frame, and no frame is logged before it. A
     * replay, a chunked run and a rewind apply it at the same stamp. Refusals are run.input's, and a param edit is
     * judged under the state it applies under: behind a waiting input or an instant before the stamp, it is asked on a
     * fork first (settle.js), and the run moves only when the answer is that it is taken. A refused call changes
     * nothing. @param {Record<string, any>} e
     */
    inputNow(e) {
      if (e && typeof e === "object" && e.T !== undefined) throw new Error("run.inputNow stamps the input itself (run.T, or the first millisecond after it): pass no T, or use run.input");
      const entry = inputEntry({ ...e, T: atOnceStamp() }, toQ);
      if (behind(entry)) {
        const refused = settler.fork(entry.T, () => problem(entry, { atOnce: true }));
        if (refused) throw refused;
        later.release(entry.T);
        // judged again on the run itself, which a value only a run moved this far takes needs; what is stamped at the
        // stamp is left for the instant there, which advance runs as a replay does
        settler.approach(entry.T);
      }
      insert(entry, true);
      moveTo(entry.T);
      return entry;
    },
    /**
     * What an input would be refused for, with no effect: the RunError `inputNow(e)` would throw (no `T`: stamped as
     * inputNow stamps it), or `input(e)` at `e.T`; null when it would be logged. It is the log's own check, run
     * without logging: one function answers for both. Nothing of the run changes: a param edit put in force at once on
     * a run that is not settled is answered on a fork, which is put back (settle.js). A build-time param edit is judged
     * by calling the host's `build`, as the call would, and a value's answer is kept until the next logged input
     * (a forked answer, until the run or the log moves), so the two differ only for a host whose build changes its
     * answer with no input logged. A stamp
     * `input` would throw a plain Error for (at or before the last instant run, or before an input already applied)
     * throws it here too.
     * @param {Record<string, any>} e @returns {RunError | null}
     */
    refusal(e) {
      const { lastT } = at;
      /** @type {Entry} */
      let entry;
      // a kind the log no longer has is a refusal too (log.js), so it is the answer, not a throw
      try { entry = inputEntry({ ...e, T: e.T ?? atOnceStamp() }, toQ); } catch (x) {
        if (x instanceof RunError) return x;
        throw x;
      }
      if (lastT && cmp(entry.T, lastT) <= 0) throw new Error(`an input stamped ${qText(entry.T)} is not after the last instant run, ${qText(lastT)}`);
      const atOnce = e.T === undefined;
      if (atOnce && behind(entry)) return settler.ask(entry, () => problem(entry, { atOnce }));
      return problem(entry, { question: true, atOnce });
    },
    /**
     * Whether the run would put an input in force, with no effect: false for one `refusal` refuses, and for a rebuild
     * that would be logged and fail (its record is tried, init and all, on a fork). A host asks before it discards a
     * later history for an edit. @param {Record<string, any>} e @returns {boolean}
     */
    takes(e) {
      if (run.refusal(e)) return false;
      if (e.kind !== "rebuild") return true;
      const entry = inputEntry({ ...e, T: e.T ?? atOnceStamp() }, toQ);
      const p = mustPart(/** @type {string} */ (entry.part));
      return settler.fork(entry.T, () => trialBuild(p, /** @type {Record<string, any>} */ (entry.record), entry.package ?? null, undefined, entry.unset).ok);
    },
    /**
     * An edit of records: the later history dropped and each rebuild input put in force at once, all at one stamp
     * (the one inputNow would take) and in order, all of them or none, so no scrub falls between two of one edit. When one fails (a failed rebuild is otherwise only logged), or something throws, the run,
     * its log and its later history are put back as they were. Answers why each that would fail did, with its part;
     * empty when all are in force. @param {Array<Record<string, any>>} es @returns {Array<{ part: string, code?: string, message: string }>}
     */
    rebuildNow(es) {
      return settler.attempt(() => {
        run.dropLater();
        const T = atOnceStamp();
        const before = builds.length;
        const entries = es.map((e) => {
          if (e.T !== undefined) throw new Error("run.rebuildNow stamps its inputs itself, all at one stamp: pass no T");
          const entry = inputEntry({ ...e, T }, toQ);
          insert(entry, true);
          return entry;
        });
        moveTo(T);
        return builds.slice(before).filter((b) => !b.ok && b.input !== undefined && entries.includes(inputs[b.input]))
          .flatMap((b) => b.diagnostics.map((d) => ({ .../** @type {{ code?: string, message: string }} */ (d), part: b.part })));
      }, (failed) => !failed.length);
    },
    /** The records a tapped Event output (`<part>.out.<output>`, named in createRun's `taps`) pushed, in order, each with its instant in seconds. @param {string} handle */
    tapped(handle) { return taps.read(handle); },
    /**
     * A value output as a wire from it would read it, before any conversion: the part's compiled output on its committed
     * state and params; null when its init failed. An Event output, or a name the part lacks, throws.
     * @param {string} part @param {string} port
     */
    output(part, port) {
      const p = mustPart(part);
      const values = Object.values(p.compiled.ports.out).filter((o) => !isEvent(o)).map((o) => o.name);
      if (!values.includes(port)) throw new Error(`run.output: ${part} has no value output '${port}': its value outputs are ${values.join(", ") || "none"}`);
      if (p.state === null && !p.compiled.declared.has(port)) return null;
      return p.compiled.outputs[port]?.(p.state, p.params) ?? null;
    },
    /**
     * What stopped a part, the code and the instant (null: at init), or null while it is not stopped. A rebuild that
     * changes its build restarts it, and a rewind takes the stop back. @param {string} part
     */
    stopped(part) { const by = mustPart(part).stoppedBy; return by && { ...by }; },
    /** A part's state now; null when its init failed. @param {string} part */
    state(part) { return mustPart(part).state; },
    /**
     * A part's snapshot: its state, revision and the instant it was committed at (null: init's).
     * @param {string} part
     */
    snapshot(part) {
      const p = mustPart(part);
      return { state: p.state, revision: p.revision, T: p.snapT ? qText(p.snapT) : null };
    },
    /**
     * A part's params as its Kernels read `$` now, frozen: the declared values, then every param input applied; a
     * rewind, a restore and a rebuild leave what the run holds after them (a host reads this, not its own copy).
     * @param {string} part
     */
    params(part) { return Object.freeze({ ...mustPart(part).params }); },
    /**
     * The params of `part` that are set, with their values now: those `options.params` gave or an applied param input
     * (a wire's included) set, less those a rebuild has unset. The others take what their record declares. A host that
     * builds the part from an edited text hands the build these and no others.
     * @param {string} part
     */
    setParams(part) { return Object.freeze(paramFeed.setValues(mustPart(part))); },
    /** A part's content key. @param {string} part */
    key(part) { return mustPart(part).key; },
    /** Drops (by a keepLast input; to a stopped part; by a wire's overflow policy) and slowdowns so far. */
    stats() { return { ...delivery.counts(), slowdowns: slowdowns(inputs.slice(0, s.cursor)) }; },
    /**
     * Back to `t`: the nearest checkpoint at or before it restored, then run forward. Inputs stamped after `t` are
     * dropped: a rewind starts a new branch. With `keepLater` they are held instead (later.js), to be played again
     * as the run moves forward, until `dropLater`. @param {number | Q} t @param {{ keepLater?: boolean }} [o]
     */
    rewind(t, o = {}) {
      const target = toQ(t);
      const was = s.now;
      const reached = later.to() ?? was;
      const end = o.keepLater && cmp(reached, target) > 0 ? reached : null;
      later.release(target);
      if (!o.keepLater) later.drop();
      const { list } = checkpoints;
      let i = list.length - 1;
      while (i > 0 && list[i].T && cmp(list[i].T, target) > 0) i--;
      const cp = list[i];
      list.length = i + 1;
      checkpoints.restore(cp);
      s.now = cp.T ?? q(0);
      // a rewind that keeps and has nothing to go back over leaves what waits ahead where it is
      if (end || !o.keepLater) {
        let from = inputs.length;
        while (from > s.cursor && cmp(inputs[from - 1].T, target) > 0) from--;
        const tail = inputs.splice(from);
        frameLog.dropAfter(target);
        if (end) later.keep(tail, end);
      }
      scan.reset();
      judge.forget();
      s.changes++;
      advance(target);
      if (cmp(s.now, was) !== 0) s.jumps++;
      return run;
    },
  };
  return run;
}
