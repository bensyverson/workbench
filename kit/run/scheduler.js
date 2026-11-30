// createRun: a composed workbench, run (the clocks draft, as ruled 2026-11-26). One workbench time T in exact
// rationals; at each instant the parts due step in wire order (a producer before its consumers), each reading its
// producers' latest snapshots (a delayed wire, the previous instant's) and taking its Events exactly once, in order.
// Outside inputs come from the input log, stamped with T; rebuilds land between instants (kit/build keys them and
// writes their events). A run is a pure function of the composed record, the params and the log. Instant selection
// is instants.js; frame stamps and the slowdown N001 frames.js; wires, queues and wire order wires.js.

import { q, cmp, sub, toNumber, qText } from "../define/rational.js";
import { needsRebuild, misfit } from "../define/params.js";
import { clockOf } from "../define/runtime.js";
import { queueProblems, catchUpOf } from "../compose/queues.js";
import { PAGE, pageRuntimeFor } from "../compose/page.js";
import { parseSeam } from "../seam/index.js";
import { partKey, compositionKey, canonical, stateHash, nextRevision, buildEvent, paramTrigger, packageTrigger, glueTrigger, why as buildWhy } from "../build/index.js";
import { compilePart } from "./compile.js";
import { RunError } from "./codes.js";
import { makePart, filesOf, runInit, runStep, deepFreeze, defaults, restoreGlobals, PART_FIELDS } from "./part.js";
import { slowdowns, inputEntry, afterMs } from "./log.js";
import { createFrameLog, framesTo, createSlowdown } from "./frames.js";
import { running, nextInstant as instantAfter, awaitingFrame as waitsOnFrame, due } from "./instants.js";
import { ends, makeWires, wireOrder, readInputs, intake } from "./wires.js";
import { createDelivery } from "./delivery.js";
import { createParamFeed, intoParam } from "./param-wires.js";
import { outsideWires, checkedIn, delivered, createTaps, OUTSIDE } from "./outside.js";
import { grouped, isEvent, maxPort } from "./members.js";
import { checkedControl } from "./control-input.js";
import { createPlanner } from "./replan.js";
import { toQ } from "./seconds.js";
import { clockSourceOf, tickProblem, takesFrames } from "./clock.js";
import { CLOCK_DEFAULT } from "../compose/clock.js";

/** @import { Q } from "../define/rational.js" */
/** @import { Runtime } from "../define/runtime.js" */
/** @import { Composed } from "../compose/compose.js" */
/** @import { Part } from "./part.js" */
/** @import { RunDiagnostic } from "./codes.js" */
/** @import { BuildEvent } from "../build/event.js" */
/** @import { Entry } from "./log.js" */
/** @import { Place } from "./instants.js" */
/** @import { Wire, View } from "./wires.js" */

/**
 * What a run takes besides the composed record. `runtimes` match parts by Dialect name; `packages` give each part's
 * package content key (kit/package's) by name; `params` each part's param values; `inputs` the input log to run
 * (a replay, or a scripted run); `frames` (read only when the composed record's `clock` is "display"; a run with clock "none" has no frames) is "nominal" (frame parts every 1/60 s: headless) or "display" (at the
 * log's frame entries: the real-time driver writes them); `build(part, params)` rebuilds a part whose build-time
 * param changed (the host runs its Program again); `dev` (default true) freezes state and checks each step twice.
 * @typedef {{ runtimes: Runtime[], packages?: Array<{ name: string, content?: string | null }>, params?: Record<string, Record<string, unknown>>, inputs?: Array<Record<string, any>>, seed?: number, dev?: boolean, frames?: "nominal" | "display", catchUp?: number, checkpointEvery?: number, taps?: string[], build?: (part: string, params: Record<string, unknown>) => Record<string, any> }} RunOptions
 */
/** @typedef {{ T: string, hash: string, parts: Record<string, string> }} InstantHash */

/**
 * A trial of a rebuild (trialBuild): why the record cannot be put in force, or what puts it in force: the same build
 * under a new record (`same`), or a new one with its plan and its init's state.
 * @typedef {{ ok: false, diagnostics: Array<{ code?: string, message: string }> }
 *   | { ok: true, same: true, after: { key: string, record: Record<string, any>, kernels: any }, params: Record<string, unknown> }
 *   | { ok: true, same: false, after: { key: string, record: Record<string, any>, kernels: any }, next: Pick<Part, "record" | "compiled" | "clock" | "key" | "content" | "revision" | "rng" | "params">, planned: { plan: import("./replan.js").Plan, moved: import("./replan.js").Moved[] }, init: { state: any } }} Started
 */

/**
 * The most answers run.refusal keeps for one part before it starts over: a bound, not a tuning. Starting over drops
 * them all, so a check that asks about more values than this at every frame builds each one at every frame: the
 * bound is above what a view asks (128 range inputs of 511 steps), and an answer is a short key and a code.
 */
const JUDGED_MAX = 65536;

/** What a consumer of the page reads of it: no state, and one revision. @type {View} */
const PAGE_VIEW = Object.freeze({ state: null, revision: 1, part: null });

/**
 * Starts a run of a composed workbench: every part compiled, clocked and keyed, its init run. Throws a RunError when
 * a clock does not read (N006) or a reliable queue can overflow (S116).
 * @param {Composed} composed @param {RunOptions} options
 */
export function createRun(composed, options) {
  const dev = options.dev ?? true;
  const seed = options.seed ?? 0;
  // what moves the run's time is the composed record's to say (clock.js); a run with no clock has no frames at all
  const source = clockSourceOf(composed);
  const clockSource = source.ok ? source.clock : CLOCK_DEFAULT;
  const frames = takesFrames(clockSource) ? options.frames ?? "nominal" : "nominal";
  const catchUp = catchUpOf(options.catchUp);
  const every = (() => { try { return toQ(options.checkpointEvery ?? 1); } catch (e) { throw new Error(`checkpointEvery: ${/** @type {Error} */ (e).message}`); } })();
  if (every.n === 0) throw new Error("checkpointEvery is above 0: an interval of 0 would checkpoint at every instant forever");
  /** @type {RunDiagnostic[]} */
  const diagnostics = [];
  /** @type {BuildEvent[]} */
  const builds = [];
  /** @type {InstantHash[]} */
  const hashes = [];
  /** @type {Entry[]} */
  const inputs = [];
  const frameLog = createFrameLog();
  const slowdown = createSlowdown(diagnostics);
  /** @type {any[]} */
  const checkpoints = [];
  /**
   * Where the run stands between instants (instants.js). An input applied ahead of the next instant sets the floor:
   * a part it restarted counts its clock from there, not from the last instant run (ruling R2).
   * @type {Place}
   */
  const at = { lastT: null, floor: null, frames, log: frameLog };

  /** Whether the composition has the built-in page part; a user part that happens to be named "page" is not it. */
  const hasPage = composed.parts.some((cp) => cp.dialect === PAGE && cp.name === PAGE);
  /** The page's Controls, as the composed record lists them (declared Controls), each with its parsed seam. */
  const pageControls = /** @type {Record<string, any>} */ (composed.parts.find((cp) => cp.dialect === PAGE && cp.name === PAGE)?.controls ?? {});
  const controlSeams = new Map(Object.entries(pageControls).map(([n, c]) => [n, /** @type {any} */ (parseSeam(c.seam)).type]));
  /** @type {Array<{ code: string, message: string }>} */
  const refused = [];
  if (!source.ok) refused.push({ code: "N007", message: source.message });
  if (!Array.isArray(composed.frames)) refused.push({ code: "N007", message: "the composed record has no `frames` list (kit/compose gives every record one, empty when the glue relates no frames), so a rebuild could not plan its glue edges again" });
  for (const w of composed.wires) {
    if (w.overflow !== undefined && w.overflow !== null && w.overflow !== "keepLast" && w.overflow !== "keepFirst") refused.push({ code: "N007", message: `wire ${w.from} → ${w.to}: overflow is ${JSON.stringify(w.overflow)}, not "keepLast" or "keepFirst"` });
    for (const c of w.convert) if (typeof c.fromId !== "string" || typeof c.toId !== "string") refused.push({ code: "N007", message: `wire ${w.from} → ${w.to}: its conversion of ${c.field || "the value"} has no fromId and toId (the frame ids kit/compose records), so a rebuild could not plan it again` });
  }
  /** The input a `to` member names, as the Dialect of the part so named declares it. @param {import("../compose/members.js").To} to */
  const namedPort = (to) => {
    const dialect = composed.parts.find((x) => x.name === to.part)?.dialect;
    const seams = options.runtimes.find((r) => r.dialect.name === dialect)?.dialect.seams;
    return to.member !== undefined ? seams?.families?.in[to.name] : seams?.in[to.name];
  };
  /** @type {Part[]} */
  const parts = [];
  composed.parts.forEach((cp, index) => {
    if (cp.dialect === PAGE && cp.name === PAGE) return; // the page never steps: its records are the log's page inputs
    // every other entry is a stepping part: the part that drew several parts' pictures as one retired (2026-11-29)
    if (Object.hasOwn(cp, "layer")) { refused.push({ code: "N007", message: `part '${cp.name}' carries a \`layer\` field: the kit has no part that draws other parts' pictures as one, and kit/compose builds no such part, so the record was changed by hand or built by an earlier kit. Show each part's picture as a view its package declares, and stack the views in the glue: .show(stack(<part>.view.<view>, <part>.view.<view>))` }); return; }
    const runtime = options.runtimes.find((r) => r.dialect.name === cp.dialect);
    if (!runtime) throw new Error(`part '${cp.name}' (${cp.dialect}) has no runtime: pass the ${cp.dialect} package's defineRuntime result in runtimes`);
    const compiled = compilePart(runtime, cp.record, namedPort);
    if (!compiled.ok) throw new RunError(compiled.diagnostics.map((d) => ({ code: /** @type {any} */ (d).code, message: `part '${cp.name}': ${/** @type {any} */ (d).message}` })));
    const pkg = options.packages?.find((p) => p.name === cp.dialect) ?? null;
    const content = pkg?.content ?? null;
    const p = makePart({ name: cp.name, index, dialect: cp.dialect, runtime, record: cp.record, compiled, key: partKey({ package: content, record: cp.record }), content, seed, params: options.params?.[cp.name], files: filesOf(pkg) });
    if (typeof p === "string") { refused.push({ code: "N006", message: `part '${cp.name}' (${cp.dialect}): ${p}` }); return; }
    const unclocked = tickProblem(clockSource, p, p.clock);
    if (unclocked) { refused.push({ code: "N016", message: unclocked }); return; }
    parts.push(p);
  });
  // an entry that is no part cannot be sized, nor can the wires that name it
  if (composed.parts.some((cp) => Object.hasOwn(cp, "layer"))) throw new RunError(refused);
  const sized = composed.parts.map((p) => ({ name: p.name, dialect: p.dialect, record: p.record }));
  // a policy trims what a step takes (ruling 7), and a page wire past its size folds (Ben, 2026-11-26): neither is refused
  const sizedWires = composed.wires.filter((w) => !intoParam(w) && w.overflow !== "keepLast" && w.overflow !== "keepFirst" && !(hasPage && ends(w.from).part === PAGE));
  for (const pr of queueProblems(sized, sizedWires.map((w) => ({ from: { part: ends(w.from).part, name: ends(w.from).port, max: w.fromMember?.port }, to: { part: ends(w.to).part, name: ends(w.to).port, max: w.toMember?.port }, delivery: w.delivery })), [...options.runtimes, pageRuntimeFor(pageControls)], { catchUp })) {
    refused.push({ code: "S116", message: `${pr.message}\n  fix: ${pr.fix}` });
  }
  const byName = new Map(parts.map((p) => [p.name, p]));
  if (refused.length) throw new RunError(refused);

  const wires = makeWires(composed, byName, hasPage ? PAGE : null);
  const fed = new Set(wires.map((w) => `${w.to.part}.${w.to.port}`));
  wires.push(...outsideWires(parts, wires));
  const taps = createTaps(options.taps ?? [], parts);
  /** @type {Map<string, Wire>} */
  const wireTo = new Map(wires.map((w) => [`${w.to.part}.${w.to.port}`, w]));
  const order = wireOrder(parts, wires);
  // the wires' conversions, planned again after a rebuild changes a part's record
  const planner = createPlanner(composed, byName, wires);

  let revision = 1;
  /** @type {Q} */
  let now = q(0);
  /** How many times a run call other than an input moved the run's place (see run.jumps). */
  let jumps = 0;
  let cursor = 0;
  /** The parts' snapshots as the instant began, which a delayed wire reads. @type {Map<string, View>} */
  let startView = new Map();

  const awaitingFrame = () => waitsOnFrame(parts, at);
  /**
   * The next instant: a clocked part's, or, while no clocked part is running (a run of demand parts, such as a package
   * played or tested alone), 0 when no instant has run (issue EVZck1), then the stamp of the next logged input that
   * reaches a demand part (Ben, 2026-11-27, issue qsEYlW). Beside a running clocked part an input makes none: its demand parts step at that part's instants, which
   * is what kit/compose's S116 sized their queues by. Read from the log and the parts alone, so a replay and a rewind
   * make the same instants.
   */
  const nextInstant = () => {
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
    let k = scan.mark === mark ? Math.max(scan.pos, cursor) : cursor;
    for (; k < inputs.length; k++) {
      // one stamped at the last instant (logged behind a param wire's input) is applied ahead of the next
      if (at.lastT && cmp(inputs[k].T, at.lastT) <= 0) continue;
      if (reachesDemand(inputs[k])) break;
    }
    scan = { pos: k, mark };
    return k < inputs.length ? inputs[k].T : null;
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

  /** @param {Omit<RunDiagnostic, "severity"> & { severity?: "error" | "warning" }} d */
  const report = (d) => { diagnostics.push({ severity: "error", ...d }); };
  // in a run of demand parts only, the instants are the inputs' (nextInstant): what a delayed wire or a param wire
  // carries into a demand part at one is read at the next, which only the next input makes
  if (parts.length && parts.every((p) => p.clock.kind === "demand")) {
    const late = composed.wires.filter((w) => (w.delay || ends(w.to).side === "param") && byName.has(ends(w.to).part)).map((w) => `${w.from} → ${w.to}${w.delay ? " (delayed)" : ""}`);
    if (late.length) report({ code: "N014", severity: "warning", T: "0", message: `${late.join(", ")}: every part of this run steps on demand (${parts.map((p) => p.name).join(", ")}), so its instants are the instant at 0 and the inputs' stamps (an input makes one for the demand part it reaches), and what crosses ${late.length === 1 ? "this wire" : "these wires"} at an instant is read only at the next, when the next input comes. Give one part a tick or frame clock, or, where no cycle needs the delay, drop it` });
  }
  const delivery = createDelivery(wires, byName, report);
  const { dropStopped } = delivery;
  /**
   * The record each param input was built to when it was judged, with the params and record it was built under: the
   * input applies that record when both still stand, so a value is built once, not once to judge it and once to apply
   * it. `trial` is that record's start (trialBuild), when it was tried as the input was logged, and `mark` the
   * run's `changes` then: the input commits that trial when nothing has changed since. Read once (a rewind builds
   * again).
   * @type {WeakMap<Entry, { params: Record<string, unknown>, record: Record<string, any>, built: Record<string, any>, trial?: Started, mark?: number }>}
   */
  const trials = new WeakMap();
  /**
   * Grows whenever something a trial build reads can have changed: an instant ran (a part's stream), a param was set,
   * a rebuild was put in force, a rewind restored the parts. A trial made at one count is the build at that count.
   */
  let changes = 0;
  /**
   * What run.refusal learned from the host's build, by part: each value's answer under the params and record it was
   * asked under, so a judge that asks about every value an input can send at every frame builds each once. It
   * stands only while those two do and nothing but frames is logged, and only a question reads it: an input that is
   * logged is always built. An answer that started the record (`started`) read more than the build did, and stands
   * only while that does too (startMark).
   * @type {Map<string, { params: Record<string, unknown>, record: Record<string, any>, built: Map<string, { code: string, why: string } | null>, started: Map<string, { code: string, why: string } | null>, mark: string }>}
   */
  const judged = new Map();
  const params = createParamFeed(composed, byName, report, options.params, {
    misfit: (c, e) => paramMisfit(c, e, c.record),
    unbuilt: (c, e) => {
      const b = paramBuild(c, e);
      return b && "code" in b ? b : null;
    },
  });
  /**
   * After the instant `T`, just run: each param wire's input, stamped `T`. The log's inputs stamped `T` not yet
   * applied go with it (a run from a log), so what the log holds is not added twice. @param {Q} T
   */
  const feedParams = (T) => {
    if (!params.any) return;
    /** @type {Entry[]} */
    const logged = [];
    for (let k = cursor; k < inputs.length && cmp(inputs[k].T, T) === 0; k++) logged.push(inputs[k]);
    params.feed(T, logged, insert);
  };
  /**
   * Stops a part: a stopped part takes no Events (Ben, 2026-11-26), so the records waiting for it are dropped and
   * counted, as are those sent to it until a rebuild restarts it with empty queues.
   * @param {Part} p @param {{ code: string, message: string }} r @param {Q | null} T
   */
  const stop = (p, r, T) => {
    p.stopped = true;
    report({ code: r.code, message: r.message, part: p.name, T: T ? qText(T) : null, revision: p.revision });
    for (const w of wires) if (w.to.part === p.name && w.queue.length) dropStopped(w, w.queue.splice(0).length, T);
  };
  /**
   * Commits a state, and the params as they stand at it: a param input or a same-key rebuild changes `$` with no
   * commit, which is how a demand part is seen to have a param changed since it last stepped (instant).
   * @param {Part} p @param {any} s @param {Record<string, unknown>} values  the value inputs it was committed under
   */
  const commitState = (p, s, values) => { p.state = s; p.hash = stateHash(s); p.lastInputs = values; p.lastParams = p.params; };

  for (const p of parts) {
    const r = runInit(p, dev);
    if ("state" in r) commitState(p, r.state, defaults(p)); else stop(p, r, null);
  }

  for (const e of options.inputs ?? []) insert(inputEntry(e, toQ));

  /**
   * Adds an input to the log, in stamp order (after every entry with the same or an earlier stamp), or throws what it
   * is refused for. With `dry`, it only judges: every check runs and nothing is added (run.refusal). `atOnce` says the
   * call moves the run to the stamp as it logs (inputNow), so no frame can be logged before it (paramProblem).
   * @param {Entry} e @param {boolean} [dry] @param {boolean} [atOnce]
   */
  function insert(e, dry = false, atOnce = false) {
    let i = inputs.length;
    while (i > 0 && cmp(inputs[i - 1].T, e.T) > 0) i--;
    if (i < cursor) {
      const { lastT } = at;
      if (lastT && cmp(e.T, lastT) <= 0) throw new Error(`an input stamped ${qText(e.T)} would change instants already run (the last ran at ${qText(lastT)})`);
      throw new Error(`an input stamped ${qText(e.T)} comes before one already applied, at ${qText(inputs[cursor - 1].T)} (the run is at ${qText(now)})`);
    }
    if (e.kind === "frame" && !takesFrames(clockSource)) throw new RunError([{ code: "N016", message: `a frame input at ${qText(e.T)}, and the composed record's clock is "none": no display drives this run, which steps only when a control, in, param or rebuild input arrives, so it is not logged and the run is unchanged` }]);
    if (e.kind === "in" && byName.has(e.part ?? "")) {
      // the log holds its own copy; what does not fit, or has no queue to go to, is refused before it is logged
      const p = /** @type {Part} */ (byName.get(/** @type {string} */ (e.part)));
      e = checkedIn(e, p, fed, qText, (family, member) => memberLater(p, i, family, member));
    } else if (e.kind === "control" && e.part === PAGE && hasPage) {
      // the log holds its own copy, checked as it is copied (control-input.js): the Control, its seam, its declared range
      e = checkedControl(e, pageControls, controlSeams, qText);
    } else if (e.kind === "control" && byName.has(e.part ?? "")) {
      throw new RunError([{ code: "N011", part: e.part, message: `a control input at ${qText(e.T)} names the part '${e.part}': only the built-in page takes control inputs, and a part takes a control as an Event input with that control's seam (an in input, or a wire from page.out.${e.name}), so it is not logged and the run is unchanged` }]);
    } else if (e.kind !== "frame" && !byName.has(e.part ?? "")) {
      throw new RunError([{ code: "N009", message: `an input names no part '${e.part}': the parts are ${parts.map((x) => x.name).join(", ")}; a ${e.kind} input at ${qText(e.T)}, so it is not logged and the run is unchanged` }]);
    }
    if (e.kind === "param") paramProblem(e, i, dry, atOnce);
    if (dry) return;
    // whatever a host changed about its build, it put in force by an input: what a question learned no longer stands
    if (e.kind !== "frame") judged.clear();
    inputs.splice(i, 0, e);
    if (i < scan.pos) scan.pos = i;
    if (e.kind === "frame") frameLog.add(e.T);
  }

  /**
   * The records that can be in force for `p` at the log position `i`: its record now, and the record of each rebuild
   * of it logged before `i` and not yet applied (a rebuild can fail and keep the record before it, so any of them can
   * be the one). Null when one is not knowable before it applies: a build-time param edit of `p` before `i`, whose
   * record only the host's build gives.
   * @param {Part} p @param {number} i @returns {Array<Record<string, any>> | null}
   */
  function recordsAt(p, i) {
    const records = [p.record];
    for (let k = cursor; k < i; k++) {
      const x = inputs[k];
      if (x.part !== p.name) continue;
      if (x.kind === "rebuild") records.push(/** @type {Record<string, any>} */ (x.record));
      else if (x.kind === "param" && options.build && records.some((r) => needsRebuild(r, [/** @type {string} */ (x.name)]))) return null;
    }
    return records;
  }

  /**
   * Whether a member of an input family `p` lacks now can be one when an input logged at position `i` applies: a
   * rebuild logged before it has the member, or what is in force then is not knowable yet (recordsAt). It is judged
   * again as it applies.
   * @param {Part} p @param {number} i @param {string} family @param {string} member
   */
  function memberLater(p, i, family, member) {
    const records = recordsAt(p, i);
    return !records || records.slice(1).some((record) => {
      try { return Object.hasOwn(p.runtime.grammar.lower(record).seams?.families.in[family] ?? {}, member); } catch { return false; }
    });
  }

  /**
   * One `in` input applied: delivered on its input's queue. One whose member is no longer there is not delivered, and
   * noted.
   * @param {Part} p @param {Entry} e
   */
  function applyIn(p, e) {
    const name = /** @type {string} */ (e.name);
    if (!p.compiled.ports.in[name]) { report({ code: "N011", severity: "warning", message: `an in input at ${qText(e.T)} to ${p.name}.in.${name}: the record in force has no such member, so it is not delivered`, part: p.name, T: qText(e.T), revision: p.revision }); return; }
    delivery.deliver(/** @type {Wire} */ (wireTo.get(`${p.name}.${name}`)), [delivered(p, name, e.value)], e.T);
  }

  /**
   * Why a rebuild to `compiled` cannot keep the composition's wires: a wire on a member the new record lacks (S111), or
   * a new required member of an input family that no wire feeds (S113). kit/compose refuses the same at the glue.
   * @param {Part} p @param {import("./compile.js").Compiled} compiled
   */
  function memberProblems(p, compiled) {
    const out = [];
    for (const w of wires) {
      if (w.from.part === OUTSIDE) continue;
      const gone = w.to.part === p.name && !compiled.ports.in[w.to.port] ? `${p.name} has no input '${w.to.port}'` : w.from.part === p.name && !compiled.ports.out[w.from.port] ? `${p.name} has no output '${w.from.port}'` : null;
      if (gone) out.push({ code: "S111", message: `${w.text}: with this record ${gone}, and the wire is on it` });
    }
    for (const i of Object.values(compiled.ports.in)) if (i.of && i.required && !fed.has(`${p.name}.${i.name}`)) out.push({ code: "S113", message: `with this record the required input ${p.name}.in.${i.name} has no wire` });
    return out;
  }

  /**
   * Why a param input cannot apply under `record`: a value that does not fit the param's declaration (its type,
   * finite, min..max, options; N008: applied, one past a build-time param's range would throw in the rebuild, and a
   * run-time one would run with a value no control can give), or a build-time param with no build option (N010).
   * Null when it can; a param the record does not declare is the host's.
   * @param {Part} p @param {Entry} e @param {Record<string, any>} record @returns {{ code: string, why: string } | null}
   */
  function paramMisfit(p, e, record) {
    const name = /** @type {string} */ (e.name);
    const decl = record.params?.[name];
    const bad = decl && typeof decl === "object" ? misfit(e.value, decl) : null;
    if (bad) return { code: "N008", why: `${p.name}.$.${name} ${bad}` };
    if (!options.build && needsRebuild(record, [name])) return { code: "N010", why: `${p.name}.$.${name} is read at build time, so changing it rebuilds the part, and the run was given no build(part, params)` };
    return null;
  }

  /**
   * What a param input builds, under the part's record and params now: the host's record when build-time code reads
   * the param (kept for when the input applies), or why the part does not build with the value (N017: the host's
   * build threw, its Program refusing the value, or gave no record). Null when nothing is built: a run-time param,
   * or a run with no build (paramMisfit's N010). With `start` (the run stands as it will when the input applies:
   * nothingBefore), the record is started on a trial too, and one the run cannot put in force (unstarted) is N017 as
   * well; the trial is kept with the record, and the input commits it.
   * @param {Part} p @param {Entry} e @param {boolean} [start]
   * @returns {{ record: Record<string, any>, trial?: Started } | { code: string, why: string } | null}
   */
  function paramBuild(p, e, start = false) {
    const name = /** @type {string} */ (e.name);
    if (!options.build || !needsRebuild(p.record, [name])) return null;
    const kept = trials.get(e);
    trials.delete(e);
    if (kept && kept.params === p.params && kept.record === p.record) return { record: kept.built, ...(kept.trial && kept.mark === changes ? { trial: kept.trial } : {}) };
    /** @type {Record<string, any>} */
    let built;
    try {
      built = options.build(p.name, { ...p.params, [name]: e.value });
      if (built === null || typeof built !== "object") throw new Error("its build gave no record");
    } catch (x) {
      return { code: "N017", why: `${p.name}.$.${name} is read at build time, and ${p.name} does not build with ${JSON.stringify(e.value)}: ${x instanceof Error ? x.message : String(x)}` };
    }
    if (!start) { trials.set(e, { params: p.params, record: p.record, built }); return { record: built }; }
    const trial = trialBuild(p, built, null, { [name]: e.value });
    if (!trial.ok) return unstarted(p, e, trial.diagnostics);
    trials.set(e, { params: p.params, record: p.record, built, trial, mark: changes });
    return { record: built, trial };
  }

  /**
   * Why a build-time param input is not applied when the host's build gave a record and the run cannot put it in
   * force (it does not lower, its clock does not read, its re-plan fails, its init throws or returns a state that does
   * not fit): N017, naming what failed.
   * @param {Part} p @param {Entry} e @param {Array<{ code?: string, message: string }>} diagnostics
   */
  function unstarted(p, e, diagnostics) {
    const d = diagnostics[0];
    return { code: "N017", why: `${p.name}.$.${e.name} is read at build time, and ${p.name} does not build with ${JSON.stringify(e.value)}: the record its build gave does not start (${d?.code ? `${d.code} ` : ""}${d?.message ?? "no diagnostic"})` };
  }

  /**
   * Refuses a param input, before it is logged at position `i`, that cannot apply under any record that can be in
   * force at its instant (recordsAt). When that record is not knowable yet, or more than one can be in force, it is
   * logged and judged again as it applies, against the record then in force (applyInputs). A build-time edit that
   * fits is built here too, and refused when the part does not build with it (N017), when what it will build under
   * is what stands now: no param or rebuild input of the part is logged before it and not yet applied (an in input
   * to the part changes neither its params nor its record), and, when a param wire sets a param of the
   * part, nothing comes before its stamp at which that wire could (nothingBefore: no instant, no display frame yet
   * to be logged, no param or rebuild input of any part waiting). Otherwise it is built as it applies. When nothing
   * comes before it, wire or no wire, the record the build gave is started on a trial as well (paramBuild), so one
   * that does not start is refused here too. A param wire's own input (`wire`) is the exception: it is judged for fit
   * only, and built and started as the live run did it (by its feed, and as it applies), so a log the run wrote is
   * never refused. Only what is logged by now counts: an input a host logs later with an
   * earlier stamp is not seen, and the edit is judged again as it applies. With `dry` (a question, run.refusal) the
   * build's answer is kept and read again (`judged`).
   * @param {Entry} e @param {number} i @param {boolean} [dry] @param {boolean} [atOnce]
   */
  function paramProblem(e, i, dry = false, atOnce = false) {
    const p = /** @type {Part} */ (byName.get(e.part ?? ""));
    const records = recordsAt(p, i);
    if (!records) return;
    const misfits = records.map((r) => paramMisfit(p, e, r));
    // named by the record the log promises: the last rebuild's
    const last = misfits.at(-1);
    if (last && misfits.every(Boolean)) throw new RunError([{ code: last.code, part: p.name, message: `a param input at ${qText(e.T)}: ${last.why}, so it is not logged and the run is unchanged` }]);
    // a wire's own input is never built or started here: the feed that made it built it after its instant
    // (param-wires.js), and it is started as it applies, so one whose record does not start is logged and noted. A
    // run from that log hands the entry here before any instant, where a trial would refuse what the live run logged
    if (last || e.wire) return;
    for (let k = cursor; k < i; k++) if (inputs[k].part === p.name && (inputs[k].kind === "param" || inputs[k].kind === "rebuild")) return;
    const quiet = nothingBefore(e, i, atOnce);
    if (params.sets(p.name) && !quiet) return;
    const b = dry ? judgedBuild(p, e, quiet) : paramBuild(p, e, quiet);
    if (b && "code" in b) throw new RunError([{ code: b.code, part: p.name, message: `a param input at ${qText(e.T)}: ${b.why}, so it is not logged and the run is unchanged` }]);
  }

  /**
   * Whether the run stands, when the input `e` logged at position `i` applies, as it stands now: no param or rebuild
   * input of any part waits in the log before it (one can restart a stopped part, whose instants the next question
   * cannot see), and no instant comes before its stamp: the next instant is not before it, and no display frame can
   * yet be logged before it. A frame can be logged before any stamp past the run's T while a part steps on display
   * frames, whether or not a later frame is logged already; an input put in force `atOnce` has none before it.
   * @param {Entry} e @param {number} i @param {boolean} atOnce
   */
  function nothingBefore(e, i, atOnce) {
    for (let k = cursor; k < i; k++) if (inputs[k].kind === "param" || inputs[k].kind === "rebuild") return false;
    const T = nextInstant();
    if (T && cmp(T, e.T) < 0) return false;
    return atOnce || !(frames === "display" && parts.some((x) => x.clock.kind === "frame" && running(x)) && cmp(now, e.T) < 0);
  }

  /**
   * paramBuild's refusal for a question, asked of the host's build once per param, value and `start` (`judged`).
   * @param {Part} p @param {Entry} e @param {boolean} start
   */
  function judgedBuild(p, e, start) {
    let j = judged.get(p.name);
    if (!j || j.params !== p.params || j.record !== p.record) judged.set(p.name, j = { params: p.params, record: p.record, built: new Map(), started: new Map(), mark: "" });
    const mark = start ? startMark(p) : "";
    if (start && j.mark !== mark) { j.started.clear(); j.mark = mark; }
    const answers = start ? j.started : j.built;
    const key = `${e.name}\n${canonical(e.value)}`;
    if (!answers.has(key)) {
      const b = paramBuild(p, e, start);
      trials.delete(e);
      if (j.built.size + j.started.size >= JUDGED_MAX) { j.built.clear(); j.started.clear(); }
      answers.set(key, b && "code" in b ? b : null);
    }
    return answers.get(key) ?? null;
  }

  /**
   * What a start of a record of `p` (trialBuild) reads beyond the part's params and record, which can change with no
   * input logged since the question: the part's stream, which its steps move and its init draws from, and the other
   * parts' builds, which the wires' plan is made from and a rebuild logged earlier and applied since changes (the
   * run's revision grows with each). A kept answer that started a record stands on this too. @param {Part} p
   */
  const startMark = (p) => `${p.rng.join()} ${revision}`;

  /**
   * Applies the log's inputs stamped at or before `T`, between instants: just before the instant `before` (null: at
   * their own stamp, ahead of the next instant), which is where a rebuild's event says it landed. A param wire's
   * input stamped `before` was made by that instant, so it and the log after it wait until the instant has run.
   * @param {Q} T @param {Q | null} before
   */
  function applyInputs(T, before) {
    while (cursor < inputs.length && cmp(inputs[cursor].T, T) <= 0) {
      if (before && inputs[cursor].wire && cmp(inputs[cursor].T, before) === 0) return;
      const e = inputs[cursor++];
      if (e.kind === "frame") { slowdown.frame(e); continue; }
      // a page input is the page part's Event: one record on each wire from that control, at the input's stamp, so
      // every press and release reaches its consumers in log order (Ben, 2026-11-26; ada0afe kept only the latest)
      if (e.kind === "control" && e.part === PAGE && hasPage) { for (const w of wires) if (w.from.part === PAGE && w.from.port === e.name) delivery.deliver(w, [e.value], e.T); continue; }
      // insert refused an input naming no part (N009)
      const p = /** @type {Part} */ (byName.get(e.part ?? ""));
      if (e.kind === "in") applyIn(p, e);
      else if (e.kind === "param") {
        // judged against the record in force now: one logged behind a rebuild or a build-time edit was not knowable
        const no = paramMisfit(p, e, p.record);
        if (no) { report({ code: no.code, message: `a param input at ${qText(e.T)}: ${no.why}, so it is not applied; ${p.name} keeps its build`, part: p.name, param: e.name, T: qText(e.T), revision: p.revision }); continue; }
        // built before anything is set: a value the part does not build with leaves its params and its build alone
        const b = paramBuild(p, e);
        trials.delete(e);
        // a wire held at a value the part does not build with does not log it again, and says so once per value
        if (b && "code" in b) { if (!params.notApplied(e, p, b)) report({ code: b.code, message: `a param input at ${qText(e.T)}: ${b.why}, so it is not applied; ${p.name} keeps its build`, part: p.name, param: e.name, T: qText(e.T), revision: p.revision }); continue; }
        const name = /** @type {string} */ (e.name);
        if (b) {
          // the value goes into $ with the build made with it, or not at all: a record that does not start leaves both
          const failed = rebuild(p, b.record, paramTrigger(p.record, name, p.params[name], e.value), null, before ?? e.T, { [name]: e.value }, b.trial);
          if (failed) {
            const no = unstarted(p, e, failed);
            if (!params.notApplied(e, p, no)) report({ code: no.code, message: `a param input at ${qText(e.T)}: ${no.why}, so it is not applied; ${p.name} keeps its params and its build`, part: p.name, param: name, T: qText(e.T), revision: p.revision });
            continue;
          }
        } else { p.params = { ...p.params, [name]: e.value }; changes++; }
        params.noteSet(p.name, name, e);
      } else if (e.kind === "rebuild") {
        const trigger = e.trigger ?? (e.package ? packageTrigger({ key: p.content }, { key: e.package.content ?? null }) : glueTrigger());
        rebuild(p, /** @type {Record<string, any>} */ (e.record), trigger, e.package ?? null, before ?? e.T);
      }
    }
  }

  /**
   * What a rebuild of `p` to `record` would put in force, with nothing changed: the record compiled, clocked and
   * keyed, and, when its key is not the one in force, every wire's conversions planned again and init run on a trial
   * copy. Not ok when it does not lower, its clock does not read, the plan fails, or init throws or returns a state
   * that does not fit. `edit` is the param values the rebuild sets (a param input's), which `$` holds from it on.
   * @param {Part} p @param {Record<string, any>} record @param {{ content?: string | null } | null} pkg @param {Record<string, unknown>} [edit]
   * @returns {Started}
   */
  function trialBuild(p, record, pkg, edit) {
    const compiled = compilePart(p.runtime, record, namedPort);
    const clock = compiled.ok ? clockOf(p.runtime, record) : null;
    const unclocked = clock?.ok ? tickProblem(clockSource, p, clock.clock) : null;
    if (!compiled.ok || !clock?.ok || unclocked) {
      return { ok: false, diagnostics: !compiled.ok ? /** @type {Array<{ code?: string, message: string }>} */ (compiled.diagnostics) : unclocked ? [{ code: "N016", message: unclocked }] : [{ code: "N006", message: `part '${p.name}' (${p.dialect}): ${/** @type {any} */ (clock).error}` }] };
    }
    const content = pkg && pkg.content !== undefined ? pkg.content : p.content;
    // a host's build can give a record no key can be made of (a cycle, a bigint): a failed build, not a throw
    /** @type {string} */
    let key;
    try { key = partKey({ package: content, record }); } catch (x) {
      return { ok: false, diagnostics: [{ message: `part '${p.name}' (${p.dialect}): the record cannot be keyed, since it is not plain data (${x instanceof Error ? `${x.name}: ${x.message}` : String(x)})` }] };
    }
    const after = { key, record, kernels: compiled.sources };
    // the record's declared values reach $ for the params nothing has set (a new default, a new param)
    const $ = params.after(p, record, edit);
    // the same key is the same build, but the record is still the one in force: what the key leaves out (its reads,
    // a param's value) is what run.composed and the next param input read
    if (key === p.key) return { ok: true, after, same: true, params: $ };
    // a wire on a member that is gone, or a required one that is new, fails the rebuild as a failed plan does
    const broken = memberProblems(p, compiled);
    if (broken.length) return { ok: false, diagnostics: broken };
    // every wire's conversions planned again for the new record's frames: a plan that fails fails the rebuild
    const planned = planner.trial(p.name, compiled);
    if (!planned.ok) return { ok: false, diagnostics: planned.diagnostics };
    // init runs on a trial copy, so a throw or a state that does not fit leaves the running part as it was
    const next = { record, compiled, clock: clock.clock, key, content, revision: nextRevision({ key: p.key, revision: p.revision }, key), rng: /** @type {Part["rng"]} */ ([...p.rng]), params: $ };
    const r = runInit({ ...p, ...next }, dev);
    if (!("state" in r)) return { ok: false, diagnostics: [{ code: r.code, message: r.message }] };
    return { ok: true, after, same: false, next, planned, init: r };
  }

  /**
   * A rebuild between instants: the new record compiled and keyed; the revision bumps only when the key changes,
   * when init runs again; the Event queues are kept. A failed rebuild (one that does not lower, whose clock does not
   * read, or whose init throws or returns a state that does not fit) keeps the previous revision running, its params
   * included, and returns its diagnostics; null when it is in force.
   * @param {Part} p @param {Record<string, any>} record @param {any} trigger @param {{ content?: string | null } | null} pkg
   * @param {Q} before  the instant it lands before (when no part is due, its stamp)
   * @param {Record<string, unknown>} [edit]  the param values it sets @param {Started} [kept]  its trial, made when its input was logged and nothing has changed since
   * @returns {Array<{ code?: string, message: string }> | null}
   */
  function rebuild(p, record, trigger, pkg, before, edit, kept) {
    const boundary = { after: at.lastT ? qText(at.lastT) : null, before: qText(before) };
    const input = cursor - 1; // the log position of the input being applied
    const consumers = wires.filter((w) => w.from.part === p.name).map((w) => `${w.to.part}.in.${w.to.port}`);
    const was = { key: p.key, revision: p.revision, record: p.record, kernels: p.compiled.sources };
    const t = kept ?? trialBuild(p, record, pkg, edit);
    if (!t.ok) { builds.push(buildEvent({ part: p.name, boundary, trigger, before: was, after: null, consumers, diagnostics: t.diagnostics, input })); return t.diagnostics; }
    changes++;
    if (t.same) { builds.push(buildEvent({ part: p.name, boundary, trigger, before: was, after: t.after, consumers, input })); p.params = t.params; p.record = record; return null; }
    builds.push(buildEvent({ part: p.name, boundary, trigger, before: was, after: t.after, consumers, input, edges: t.planned.moved }));
    Object.assign(p, t.next, { lastFrameT: null, rebuilt: true, snapT: null, stopped: false });
    // from the rebuild's stamp on, what crosses a wire converts by the new plan; a queued record keeps its own
    planner.apply(t.planned.plan);
    // a drop after a later stop is noted again: once per wire per stop (ruling R3)
    delivery.restarted(p.name);
    // a member the record adds gets its queue now, so it reads as one the run started with
    for (const w of outsideWires([p], wires)) { wires.push(w); wireTo.set(`${p.name}.${w.to.port}`, w); }
    // what waited for a member this record no longer has can never be taken
    for (const w of wires) {
      if (w.from.part !== OUTSIDE || w.to.part !== p.name || !w.queue.length || p.compiled.ports.in[w.to.port]) continue;
      const n = w.queue.splice(0).length;
      w.drops += n;
      report({ code: "N001", severity: "warning", message: `${w.text}: the record now in force has no such member, so ${n === 1 ? "1 record that waited for it was" : `${n} records that waited for it were`} dropped`, part: p.name, T: qText(before), revision: p.revision });
    }
    revision++;
    commitState(p, t.init.state, defaults(p));
    return null;
  }

  /** What a wire's consumer reads of its producer: now, or as the instant began. @param {Wire} w @returns {View} */
  const viewOf = (w) => {
    const p = byName.get(w.from.part);
    if (!p) return PAGE_VIEW;
    return w.delay ? startView.get(p.name) ?? { state: p.state, revision: p.revision, part: p } : { state: p.state, revision: p.revision, part: p };
  };

  /** One instant: inputs applied, the due parts stepped in wire order, the state hashes recorded. @param {Q} T */
  function instant(T) {
    applyInputs(T, T);
    startView = new Map(parts.map((p) => [p.name, { state: p.state, revision: p.revision, part: p }]));
    /** @type {string[]} */
    const stepped = [];
    for (const p of order) {
      if (!due(p, T, frames, frameLog)) continue;
      const { values, rev, pending } = readInputs(p, T, wireTo, viewOf);
      const shown = canonical(values);
      // a demand part wakes for an Event, a changed value input, a rebuild, or a param changed since its last commit
      if (p.clock.kind === "demand" && p.stepped && !p.rebuilt && pending === 0 && shown === p.lastValues && canonical(p.params) === canonical(p.lastParams)) continue;
      /** @type {Record<string, unknown>} */
      const taken = { ...values };
      const over = intake(p, T, wireTo, catchUp);
      if (over) { stop(p, { code: "N002", message: over }, T); continue; }
      for (const i of Object.values(p.compiled.ports.in)) {
        if (!isEvent(i)) continue;
        const w = wireTo.get(`${p.name}.${i.name}`);
        taken[i.name] = Object.freeze(w ? delivery.take(w, T, p.runtime.events.in[maxPort(i)]) : []);
      }
      const inputs = { ...grouped(p.compiled, taken), $rev: Object.freeze(grouped(p.compiled, rev)) };
      const dt = p.clock.kind === "tick" ? toNumber(p.clock.period) : p.clock.kind === "frame" && p.lastFrameT ? toNumber(sub(T, p.lastFrameT)) : 0;
      const r = runStep(p, { T: toNumber(T), dt, inputs: Object.freeze(inputs), values, dev });
      if ("code" in r) { stop(p, r, T); continue; }
      commitState(p, r.state, values);
      Object.assign(p, { rng: r.rng, snapT: T, stepped: true, rebuilt: false, lastValues: shown, ...(p.clock.kind === "frame" ? { lastFrameT: T } : {}) });
      stepped.push(p.name);
      for (const [port, records] of Object.entries(r.events)) {
        taps.push(p.name, port, toNumber(T), records, deepFreeze);
        for (const w of wires) if (w.from.part === p.name && w.from.port === port) delivery.deliver(w, records, T);
      }
    }
    at.lastT = T;
    changes++;
    if (cmp(now, T) < 0) now = T;
    hashes.push({ T: qText(T), hash: stateHash(parts.map((p) => [p.name, p.revision, p.stopped, p.hash])), parts: Object.fromEntries(parts.map((p) => [p.name, p.hash])) });
    feedParams(T);
    const lastCp = checkpoints.at(-1);
    if (!lastCp.T || cmp(sub(T, lastCp.T), every) >= 0) checkpoint();
    return { T: qText(T), stepped };
  }

  /**
   * The next instant at or before `limit` (any, when null), or null. The inputs stamped before it are applied first,
   * a stamp at a time, at their own stamps (ruling R2): a rebuild among them may restart a part, whose clock then
   * counts from that stamp, whatever other parts are due. A display run whose frame part waits on a frame not yet
   * logged applies none ahead of an instant it will not run now: they wait for that frame, which may come first, and
   * then take effect at their stamps. That holds only for step(), which has no limit: a run moved to a limit
   * (runUntil, advance, a rewind, inputNow) stands there afterward, so it applies every input stamped by it, and no
   * frame can come before them (the driver and runUntil log frames after the run's T only). So whether an input is in
   * force at a T is a function of the log and that T, as a replay and a rewind need.
   * @param {Q | null} limit
   */
  function upcoming(limit) {
    for (;;) {
      const T = nextInstant();
      const runs = T && (!limit || cmp(T, limit) <= 0);
      const e = inputs[cursor];
      if (e && (!T || cmp(e.T, T) < 0) && (!limit || cmp(e.T, limit) <= 0) && (runs || limit || !awaitingFrame())) {
        applyInputs(e.T, null);
        at.floor = e.T;
        if (cmp(now, e.T) < 0) now = e.T;
        continue;
      }
      return runs ? T : null;
    }
  }

  /**
   * Runs every instant at or before `target` and applies the inputs stamped by it, from the log alone (what a replay
   * and a rewind do), a display run waiting on its next frame included. @param {Q} target
   */
  function advance(target) {
    for (let T = upcoming(target); T; T = upcoming(target)) instant(T);
    if (cmp(now, target) < 0) now = target;
  }

  /** A display run moved by runUntil, not by the driver, logs its frames up to `target` first (frames.js). @param {Q} target */
  function logFrames(target) {
    if (frames !== "display") return;
    for (const T of framesTo(frameLog, now, target, catchUp)) insert({ kind: "frame", T });
  }

  /**
   * The run's place just after the instant `at.lastT` (the start when null). It holds no `now`: an input stamped behind
   * run.T can make an instant while run.T stands later (a demand part's, or a restarted part's), and a run of the same
   * log in one go stands at that instant there, so a rewind restores run.T to it (issue P3fj7k).
   */
  function checkpoint() {
    checkpoints.push({
      T: at.lastT, cursor, revision,
      parts: parts.map((p) => Object.fromEntries(PART_FIELDS.map((f) => [f, f === "rng" ? [...p.rng] : p[f]]))),
      wires: wires.map((w) => ({ queue: [...w.queue], drops: w.drops, stopDrops: w.stopDrops, overflowDrops: w.overflowDrops, carried: w.carried })),
      lens: { hashes: hashes.length, builds: builds.length, diagnostics: diagnostics.length }, taps: taps.save(),
      ...delivery.save(), ...params.save(), plan: planner.save(),
      floor: at.floor, ...slowdown.save(),
    });
  }
  checkpoint();

  const run = {
    /** The time the run has reached, as a rational. */
    get T() { return now; },
    /** The time the run has reached, in seconds. */
    get seconds() { return toNumber(now); },
    /** The run's clock source, the composed record's `clock`: "display" or "none" (kit/compose's CLOCKS). */
    get clock() { return clockSource; },
    /**
     * A count that grows when a runUntil, advance, step or rewind moves the run's place, and never at an input: a
     * move of run.T with the count unchanged is an input's (inputNow's stamp), not a jump. A call that leaves the
     * place where it was (a step with nothing due, a seek to the place already reached, a refused argument) is no
     * jump either (issue iIwALj). The real-time driver reads it, so the display keeps its frame cadence across a
     * host's previews and resets its place only after a move.
     */
    get jumps() { return jumps; },
    /** The most workbench time one display frame may cover (the real-time driver reads it), as a rational. */
    get catchUp() { return catchUp; },
    /** The last frame at or before the time the run has reached: a display run starts at one at T = 0. */
    get lastFrame() { return frameLog.lastAt(now); },
    /** Whether a part steps on frames now. */
    get framed() { return parts.some((p) => p.clock.kind === "frame" && running(p)); },
    /** The composition's revision: bumps when any part's does. */
    get revision() { return revision; },
    /** The composition's content key: its parts' keys by identity and its wires (kit/build). */
    get compositionKey() { return compositionKey(Object.fromEntries(parts.map((p) => [p.name, p.key])), composed.wires, composed.show); },
    diagnostics, builds, hashes, checkpoints,
    /**
     * The composed record in force: each part's record now and each wire's conversions as last planned (a rebuild
     * plans them again). The record createRun was given is never changed.
     */
    get composed() { return planner.composed(); },
    /** The input log as data: the header a replay needs and every outside input, stamped with T. */
    get log() { return { header: { name: composed.name, seed, frames, catchUp: qText(catchUp), params: options.params ?? {} }, inputs: inputs.map((e) => ({ ...e, T: qText(e.T) })) }; },
    /** What a replay compares: the log, each instant's state hashes, the build events; and the T it reached. */
    record() { return { log: run.log, hashes: [...hashes], builds: [...builds], T: qText(now) }; },
    /**
     * Why parts rebuilt, as text an agent reads cold (kit/build/why.js): the builds of `part` (every part's when
     * omitted) at or after `since` (seconds, a rational or its text), from the run's own build events and input log.
     * @param {string} [part] @param {number | Q | string} [since]
     */
    why(part, since) {
      if (part !== undefined && !byName.has(part)) throw new Error(`run.why: the composition has no part '${part}': the parts are ${parts.map((x) => x.name).join(", ")}`);
      return buildWhy(builds, run.log, { part, since: since === undefined ? undefined : qText(toQ(since)) });
    },
    /** The next instant a part is due at, not run; null when none is. */
    nextInstant() { return nextInstant(); },
    /** The next instant, run; null when no part has a clock. */
    step() {
      const was = now;
      const T = upcoming(null);
      if (!T) return null;
      const i = instant(T);
      if (cmp(now, was) !== 0) jumps++;
      return i;
    },
    /**
     * Runs every instant at or before `t` (seconds, or a rational), then applies the inputs stamped by it; a display
     * run with a frame part logs frames up to `t` first. @param {number | Q} t
     */
    runUntil(t) {
      const target = toQ(t);
      const was = now;
      logFrames(target);
      advance(target);
      if (cmp(now, was) !== 0) jumps++;
      return run;
    },
    /** runUntil from the log alone, logging no frames: what a replay runs. @param {number | Q} t */
    advance(t) {
      const was = now;
      advance(toQ(t));
      if (cmp(now, was) !== 0) jumps++;
      return run;
    },
    /**
     * Adds an outside input, stamped with T (by default, the next instant; when none is due yet, T itself or, when T
     * is the last instant run, the first millisecond after it). One stamped at or before T applies at once, as
     * runUntil(T) would apply it. @param {Record<string, any>} e
     */
    input(e) {
      const { lastT } = at;
      const entry = inputEntry({ ...e, T: e.T ?? nextInstant() ?? (lastT && cmp(now, lastT) <= 0 ? afterMs(now) : now) }, toQ);
      if (lastT && cmp(entry.T, lastT) <= 0) throw new Error(`an input stamped ${qText(entry.T)} is not after the last instant run, ${qText(lastT)}`);
      insert(entry);
      if (cmp(entry.T, now) <= 0) advance(now);
      return entry;
    },
    /**
     * Adds an outside input that takes effect at once: stamped at the run's T, or the first millisecond after it when
     * an instant already ran there, and applied there (an instant due by then runs first), so the run stands at that
     * stamp. A display run waiting on its next frame does not hold it back: what a host puts in force (a rebuild of an
     * edited text, a preview while paused) is in force before the next frame, and no frame is logged before it. A
     * replay, a chunked run and a rewind apply it at the same stamp. Refusals are run.input's. @param {Record<string, any>} e
     */
    inputNow(e) {
      if (e && typeof e === "object" && e.T !== undefined) throw new Error("run.inputNow stamps the input itself (run.T, or the first millisecond after it): pass no T, or use run.input");
      const { lastT } = at;
      const entry = inputEntry({ ...e, T: lastT && cmp(now, lastT) <= 0 ? afterMs(now) : now }, toQ);
      insert(entry, false, true);
      advance(entry.T);
      return entry;
    },
    /**
     * What an input would be refused for, with no effect: the RunError `inputNow(e)` would throw (no `T`: stamped as
     * inputNow stamps it), or `input(e)` at `e.T`; null when it would be logged. It is the log's own check, run
     * without logging: one function answers for both. Nothing of the run changes; a build-time param edit is judged
     * by calling the host's `build`, as the call would, and a value's answer is kept until the next logged input
     * (`judged`), so the two differ only for a host whose build changes its answer with no input logged. A stamp
     * `input` would throw a plain Error for (at or before the last instant run, or before an input already applied)
     * throws it here too.
     * @param {Record<string, any>} e @returns {RunError | null}
     */
    refusal(e) {
      const { lastT } = at;
      /** @type {Entry} */
      let entry;
      // a kind the log no longer has is a refusal too (log.js), so it is the answer, not a throw
      try { entry = inputEntry({ ...e, T: e.T ?? (lastT && cmp(now, lastT) <= 0 ? afterMs(now) : now) }, toQ); } catch (x) {
        if (x instanceof RunError) return x;
        throw x;
      }
      if (lastT && cmp(entry.T, lastT) <= 0) throw new Error(`an input stamped ${qText(entry.T)} is not after the last instant run, ${qText(lastT)}`);
      try { insert(entry, true, e.T === undefined); } catch (x) {
        if (x instanceof RunError) return x;
        throw x;
      }
      return null;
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
    /** A part's content key. @param {string} part */
    key(part) { return mustPart(part).key; },
    /** Drops (by a keepLast input; to a stopped part; by a wire's overflow policy) and slowdowns so far. */
    stats() { return { ...delivery.counts(), slowdowns: slowdowns(inputs.slice(0, cursor)) }; },
    /**
     * Back to `t`: the nearest checkpoint at or before it restored, then run forward. Inputs stamped after `t` are
     * dropped: a rewind starts a new branch. @param {number | Q} t
     */
    rewind(t) {
      const target = toQ(t);
      const was = now;
      let i = checkpoints.length - 1;
      while (i > 0 && checkpoints[i].T && cmp(checkpoints[i].T, target) > 0) i--;
      const cp = checkpoints[i];
      checkpoints.length = i + 1;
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
      ({ cursor, revision } = cp);
      now = cp.T ?? q(0);
      for (let k = inputs.length - 1; k >= cursor; k--) if (cmp(inputs[k].T, target) > 0) inputs.splice(k, 1);
      scan = { pos: 0, mark: "" };
      judged.clear();
      changes++;
      frameLog.dropAfter(target);
      advance(target);
      if (cmp(now, was) !== 0) jumps++;
      return run;
    },
  };
  /** @param {string} name */
  function mustPart(name) {
    const p = byName.get(name);
    if (!p) throw new Error(`the run has no part '${name}': ${parts.map((x) => x.name).join(", ")}`);
    return p;
  }
  return run;
}
