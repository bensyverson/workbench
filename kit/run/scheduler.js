// createRun: a composed workbench, run (the clocks draft, as ruled 2026-11-26). One workbench time T in exact
// rationals; at each instant the parts due step in wire order (a producer before its consumers), each reading its
// producers' latest snapshots (a delayed wire, the previous instant's) and taking its Events exactly once, in order.
// Outside inputs come from the input log, stamped with T; rebuilds land between instants (kit/build keys them and
// writes their events). A run is a pure function of the composed record, the params and the log. This module sets a
// run up and moves it; the log is input-log.js, the next instant next-instant.js (and instants.js), the param judge
// param-judge.js, a rebuild rebuild.js, checkpoints checkpoints.js, settling and the fork settle.js, what a host
// calls run-api.js; frame stamps and
// the slowdown N001 are frames.js, wires, queues and wire order wires.js.

import { overriddenBy, overridesLost } from "../define/index.js";
import { q, cmp, sub, toNumber, qText } from "../define/rational.js";
import { PAGE, pageRuntimeFor } from "../workbench/page.js";
import { queueProblems, catchUpOf } from "../workbench/queues.js";
import { parseSeam } from "../seam/index.js";
import { partKey, canonical, stateHash, paramTrigger, packageTrigger, glueTrigger } from "../build/index.js";
import { compilePart } from "./compile.js";
import { RunError } from "./codes.js";
import { makePart, filesOf, runInit, runStep, deepFreeze, defaults } from "./part.js";
import { inputEntry } from "./log.js";
import { createFrameLog, createSlowdown } from "./frames.js";
import { due } from "./instants.js";
import { ends, makeWires, wireOrder, readInputs, intake } from "./wires.js";
import { createDelivery } from "./delivery.js";
import { createParamFeed, intoParam } from "./param-wires.js";
import { outsideWires, delivered, createTaps } from "./outside.js";
import { grouped, isEvent, maxPort, memberData, unbacked, unbackedProblem } from "./members.js";
import { createPlanner } from "./replan.js";
import { toQ } from "./seconds.js";
import { clockSourceOf, tickProblem, takesFrames, keepsTimeline } from "./clock.js";
import { CLOCK_DEFAULT } from "../workbench/clock.js";
import { createNextInstant } from "./next-instant.js";
import { createRebuild } from "./rebuild.js";
import { createHeld, controlRecord } from "./held.js";
import { createParamJudge } from "./param-judge.js";
import { createInputLog } from "./input-log.js";
import { createCheckpoints } from "./checkpoints.js";
import { createSettler } from "./settle.js";
import { createRunApi } from "./run-api.js";
import { createLater } from "./later.js";

/** @import { Q } from "../define/rational.js" */
/** @import { Runtime } from "../define/runtime.js" */
/** @import { Composed } from "../workbench/types.js" */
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
 * log's frame entries: the real-time driver writes them); `build(part, params, { text })` rebuilds a part whose
 * build-time param changed (the host runs its Program again: the text in force, handed to it once a rebuild has
 * carried one, else the one the composed record was built from); `dev` (default true) freezes state and checks each step twice.
 * @typedef {{ runtimes: Runtime[], packages?: Array<{ name: string, content?: string | null }>, params?: Record<string, Record<string, unknown>>, inputs?: Array<Record<string, any>>, seed?: number, dev?: boolean, frames?: "nominal" | "display", catchUp?: number, checkpointEvery?: number, taps?: string[], build?: (part: string, params: Record<string, unknown>, more?: { text?: string, args?: Record<string, unknown>, from?: import("../define/sites.js").Overridden }) => Record<string, any> }} RunOptions
 */
/** @typedef {{ T: string, hash: string, parts: Record<string, string> }} InstantHash */

/** The run's counters and place, which its modules share: the log position applied up to, what `changes` and `revision` count (below), run.T, run.jumps and the text in force. @typedef {{ cursor: number, changes: number, revision: number, now: Q, jumps: number, edited: import("./log.js").Edited | null }} RunState */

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
  if (!Array.isArray(composed.frames)) refused.push({ code: "N007", message: "the composed record has no `frames` list (the workbench check gives every record one, empty when the workbench relates no frames), so a rebuild could not plan its edges again" });
  for (const w of composed.wires) {
    if (w.overflow !== undefined && w.overflow !== null && w.overflow !== "keepLast" && w.overflow !== "keepFirst") refused.push({ code: "N007", message: `wire ${w.from} → ${w.to}: overflow is ${JSON.stringify(w.overflow)}, not "keepLast" or "keepFirst"` });
    for (const c of w.convert) if (typeof c.fromId !== "string" || typeof c.toId !== "string") refused.push({ code: "N007", message: `wire ${w.from} → ${w.to}: its conversion of ${c.field || "the value"} has no fromId and toId (the frame ids the workbench check records), so a rebuild could not plan it again` });
  }
  /** The input a `to` member names, as the Dialect of the part so named declares it. @param {import("../workbench/members.js").To} to */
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
    if (Object.hasOwn(cp, "layer")) { refused.push({ code: "N007", message: `part '${cp.name}' carries a \`layer\` field: the kit has no part that draws other parts' pictures as one, and the workbench check builds no such part, so the record was changed by hand or built by an earlier kit. Show each part's picture as a view its package declares, and stack the views in the workbench: .show({ stack: [<part>.view.<view>, <part>.view.<view>] })` }); return; }
    const runtime = options.runtimes.find((r) => r.dialect.name === cp.dialect);
    if (!runtime) throw new Error(`part '${cp.name}' (${cp.dialect}) has no runtime: pass the ${cp.dialect} package's defineRuntime result in runtimes`);
    const compiled = compilePart(runtime, cp.record, namedPort, { alone: composed.alone });
    if (!compiled.ok) throw new RunError(compiled.diagnostics.map((d) => ({ code: /** @type {any} */ (d).code, message: `part '${cp.name}': ${/** @type {any} */ (d).message}` })));
    const pkg = options.packages?.find((p) => p.name === cp.dialect) ?? null;
    const content = pkg?.content ?? null;
    const p = makePart({ name: cp.name, program: cp.program, index, dialect: cp.dialect, runtime, record: cp.record, compiled, key: partKey({ package: content, record: cp.record }), content, seed, params: options.params?.[cp.name], files: filesOf(pkg) });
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

  /**
   * `now` is run.T, `jumps` how many times a run call other than an input moved the run's place (see run.jumps), and
   * `changes` grows whenever something a trial build reads can have changed: an instant ran (a part's stream), a param
   * was set, a rebuild was put in force, a rewind restored the parts. A trial made at one count is the build at that
   * count.
   * @type {RunState}
   */
  const s = { cursor: 0, changes: 0, revision: 1, now: q(0), jumps: 0, edited: null };
  /** The parts' snapshots as the instant began, which a delayed wire reads. @type {Map<string, View>} */
  let startView = new Map();

  const scan = createNextInstant({ s, at, parts, inputs, byName, wires, hasPage });
  const { nextInstant, awaitingFrame } = scan;

  /** @param {Omit<RunDiagnostic, "severity"> & { severity?: "error" | "warning" }} d */
  const report = (d) => { diagnostics.push({ severity: "error", ...d }); };
  // in a run of demand parts only, the instants are the inputs' (nextInstant): what a delayed wire or a param wire
  // carries into a demand part at one is read at the next, which only the next input makes
  if (parts.length && parts.every((p) => p.clock.kind === "demand")) {
    const late = composed.wires.filter((w) => (w.delay || ends(w.to).side === "param") && byName.has(ends(w.to).part)).map((w) => `${w.from} → ${w.to}${w.delay ? " (delayed)" : ""}`);
    if (late.length) report({ code: "N014", severity: "warning", T: "0", message: `${late.join(", ")}: every part of this run steps on demand (${parts.map((p) => p.name).join(", ")}), so its instants are the instant at 0 and the inputs' stamps (an input makes one for the demand part it reaches), and what crosses ${late.length === 1 ? "this wire" : "these wires"} at an instant is read only at the next, when the next input comes. Give one part a tick or frame clock, or, where no cycle needs the delay, drop it` });
  }
  for (const p of parts) for (const o of unbacked(p.compiled)) report({ ...unbackedProblem(p.name, p.dialect, o), severity: "warning", part: p.name, T: null, revision: p.revision });
  const delivery = createDelivery(wires, byName, report);
  const { dropStopped } = delivery;
  const params = createParamFeed(composed, byName, report, options.params, {
    misfit: (c, e) => judge.paramMisfit(c, e, c.record),
    unbuilt: (c, e) => {
      const b = judge.paramBuild(c, e);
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
    for (let k = s.cursor; k < inputs.length && cmp(inputs[k].T, T) === 0; k++) logged.push(inputs[k]);
    params.feed(T, logged, insert);
  };
  /**
   * Stops a part: a stopped part takes no Events (Ben, 2026-11-26), so the records waiting for it are dropped and
   * counted, as are those sent to it until a rebuild restarts it with empty queues.
   * @param {Part} p @param {import("./part.js").Problem} r @param {Q | null} T
   */
  const stop = (p, r, T) => {
    p.stopped = true;
    p.stoppedBy = { code: r.code, T: T ? qText(T) : null };
    report({ ...r, part: p.name, T: p.stoppedBy.T, revision: p.revision });
    for (const w of wires) if (w.to.part === p.name && w.queue.length) dropStopped(w, w.queue.splice(0).length, T);
  };
  /**
   * Commits a state, and the params as they stand at it: a param input or a same-key rebuild changes `$` with no
   * commit, which is how a demand part is seen to have a param changed since it last stepped (instant).
   * @param {Part} p @param {any} state @param {Record<string, unknown>} values  the value inputs it was committed under
   */
  const commitState = (p, state, values) => { p.state = state; p.hash = stateHash(state); p.lastInputs = values; p.lastParams = p.params; };

  const held = createHeld({ inputs, wires, hasPage, pageControls, controlSeams, delivery });
  const { trialBuild, rebuild } = createRebuild({ s, at, wires, wireTo, fed, builds, namedPort, clockSource, planner, delivery, held, inputs, params, report, commitState, dev, alone: composed.alone });
  const judge = createParamJudge({ s, parts, byName, inputs, frames, options, nextInstant, trialBuild, params });
  const log = createInputLog({ s, at, parts, byName, inputs, fed, hasPage, pageControls, controlSeams, clockSource, frameLog, judge, scan });
  const { insert } = log;

  for (const p of parts) {
    const r = runInit(p, dev);
    if ("state" in r) commitState(p, r.state, defaults(p)); else stop(p, r, null);
  }

  for (const e of options.inputs ?? []) insert(inputEntry(e, toQ));

  /**
   * One `in` input applied: delivered on its input's queue. One whose member is no longer there is not delivered, and
   * noted.
   * @param {Part} p @param {Entry} e
   */
  function applyIn(p, e) {
    const name = /** @type {string} */ (e.name);
    if (!p.compiled.ports.in[name]) { report({ ...memberData(p.compiled, name), code: "N011", severity: "warning", message: `an in input at ${qText(e.T)} to ${p.name}.in.${name}: the record in force has no such member, so it is not delivered`, part: p.name, T: qText(e.T), revision: p.revision }); return; }
    delivery.deliver(/** @type {Wire} */ (wireTo.get(`${p.name}.${name}`)), [delivered(p, name, e.value)], e.T);
  }

  /**
   * One input applied between instants; `before` is the stamp a rebuild's event says it landed before.
   * @param {Entry} e @param {Q} before
   */
  function applyEntry(e, before) {
    if (e.kind === "frame") { slowdown.frame(e); return; }
    // a page input is the page part's Event: one record on each wire from that control, at the input's stamp, so
    // every press and release reaches its consumers in log order (Ben, 2026-11-26; ada0afe kept only the latest)
    if (e.kind === "control" && e.part === PAGE && hasPage) {
      const value = controlRecord(e, pageControls, controlSeams);
      for (const w of wires) if (w.from.part === PAGE && w.from.port === e.name) delivery.deliver(w, [value], e.T);
      return;
    }
    // insert refused an input naming no part (N009)
    const p = /** @type {Part} */ (byName.get(e.part ?? ""));
    if (e.kind === "in") applyIn(p, e);
    else if (e.kind === "param") {
      // judged against the record in force now: one logged behind a rebuild or a build-time edit was not knowable
      const no = judge.paramMisfit(p, e, p.record);
      if (no) { report({ code: no.code, message: `a param input at ${qText(e.T)}: ${no.why}, so it is not applied; ${p.name} keeps its build`, part: p.name, param: e.name, T: qText(e.T), revision: p.revision }); return; }
      // built before anything is set: a value the part does not build with leaves its params and its build alone
      const b = judge.paramBuild(p, e);
      judge.applied(e);
      // a wire held at a value the part does not build with does not log it again, and says so once per value
      if (b && "code" in b) { if (!params.notApplied(e, p, b)) report({ code: b.code, message: `a param input at ${qText(e.T)}: ${b.why}, so it is not applied; ${p.name} keeps its build`, part: p.name, param: e.name, T: qText(e.T), revision: p.revision }); return; }
      const name = /** @type {string} */ (e.name);
      if (b) {
        // the value goes into $ with the build made with it, or not at all: a record that does not start leaves both
        const held = overriddenBy(p.record);
        const failed = rebuild(p, b.record, paramTrigger(p.record, name, p.params[name], e.value), null, before, { [name]: e.value }, b.trial);
        if (failed) {
          const no = judge.unstarted(p, e, failed);
          if (!params.notApplied(e, p, no)) report({ code: no.code, message: `a param input at ${qText(e.T)}: ${no.why}, so it is not applied; ${p.name} keeps its params and its build`, part: p.name, param: name, T: qText(e.T), revision: p.revision });
          return;
        }
        for (const address of held ? overridesLost(held, overriddenBy(p.record)) : []) {
          report({ code: "N020", severity: "warning", message: `a param input at ${qText(e.T)}: with ${p.name}.$.${name} = ${JSON.stringify(e.value)} the Program no longer makes the call that the argument edit at ${p.name}.arg.${address} was made on, or makes another number of calls where it did, so which one it was cannot be told: that edit (${JSON.stringify(held?.args[address])}) is dropped`, fix: "make the edit again on a call the Program now makes", part: p.name, T: qText(e.T), revision: p.revision });
        }
      } else { p.params = { ...p.params, [name]: e.value }; s.changes++; }
      params.noteSet(p.name, name, e);
    } else if (e.kind === "rebuild") {
      const trigger = e.trigger ?? (e.package ? packageTrigger({ key: p.content }, { key: e.package.content ?? null }) : glueTrigger());
      const failed = rebuild(p, /** @type {Record<string, any>} */ (e.record), trigger, e.package ?? null, before, undefined, undefined, e.unset);
      // one edit's rebuilds carry one text, which is in force from the first of them that takes
      if (!failed && e.text !== undefined) s.edited = Object.freeze({ text: e.text, ...(e.edit === undefined ? {} : { edit: e.edit }) });
    }
  }

  /**
   * Inside the instant `T`, before its steps: the log's inputs stamped at or before it. A param wire's input stamped
   * `T` was made by that instant, so it and the log after it wait until the instant has run. @param {Q} T
   */
  function applyInputs(T) {
    while (s.cursor < inputs.length && cmp(inputs[s.cursor].T, T) <= 0) {
      if (inputs[s.cursor].wire && cmp(inputs[s.cursor].T, T) === 0) return;
      applyEntry(inputs[s.cursor++], T);
    }
  }

  /**
   * The next input, applied at its own stamp, ahead of the next instant. One at a time: whether there is an instant at
   * its stamp is asked again after each (it can restart a part, or leave no part clocked), so the order is the same
   * whether the inputs of a stamp were all logged before the first applied or each after the one before it.
   */
  function applyAhead() {
    const e = inputs[s.cursor++];
    applyEntry(e, e.T);
    at.floor = e.T;
    if (cmp(s.now, e.T) < 0) s.now = e.T;
  }

  /** The next instant as the log through the next input to apply makes it (next-instant.js). */
  const comingInstant = () => nextInstant(s.cursor + 1);

  /** What a wire's consumer reads of its producer: now, or as the instant began. @param {Wire} w @returns {View} */
  const viewOf = (w) => {
    const p = byName.get(w.from.part);
    if (!p) return PAGE_VIEW;
    return w.delay ? startView.get(p.name) ?? { state: p.state, revision: p.revision, part: p } : { state: p.state, revision: p.revision, part: p };
  };

  /** One instant: inputs applied, the due parts stepped in wire order, the state hashes recorded. @param {Q} T */
  function instant(T) {
    applyInputs(T);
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
      if (over) { stop(p, { code: "N002", ...over }, T); continue; }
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
    s.changes++;
    if (cmp(s.now, T) < 0) s.now = T;
    hashes.push({ T: qText(T), hash: stateHash(parts.map((p) => [p.name, p.revision, p.stopped, p.hash])), parts: Object.fromEntries(parts.map((p) => [p.name, p.hash])) });
    feedParams(T);
    const lastCp = checkpoints.list.at(-1);
    if (!keepsTimeline(clockSource)) return { T: qText(T), stepped };
    if (!lastCp.T || cmp(sub(T, lastCp.T), every) >= 0) checkpoints.take();
    return { T: qText(T), stepped };
  }

  /**
   * The next instant at or before `limit` (any, when null), or null. The inputs stamped before it are applied first,
   * one at a time, at their own stamps (ruling R2): a rebuild among them may restart a part, whose clock then
   * counts from that stamp, whatever other parts are due. A display run whose frame part waits on a frame not yet
   * logged applies none ahead of an instant it will not run now: they wait for that frame, which may come first, and
   * then take effect at their stamps, except those stamped at or before run.T (the rest of a stamp whose first input
   * left a part waiting). That holds only for step(), which has no limit: a run moved to a limit
   * (runUntil, advance, a rewind, inputNow) stands there afterward, so it applies every input stamped by it, and no
   * frame can come before them (the driver and runUntil log frames after the run's T only). So whether an input is in
   * force at a T is a function of the log and that T, as a replay and a rewind need.
   * @param {Q | null} limit
   */
  function upcoming(limit) {
    for (;;) {
      const T = comingInstant();
      const runs = T && (!limit || cmp(T, limit) <= 0);
      const e = inputs[s.cursor];
      if (e && (!T || cmp(e.T, T) < 0) && (!limit || cmp(e.T, limit) <= 0) && (runs || limit || !awaitingFrame() || cmp(e.T, s.now) <= 0)) {
        applyAhead();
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
    if (cmp(s.now, target) < 0) s.now = target;
  }

  const checkpoints = createCheckpoints({ s, at, parts, wires, wireTo, hashes, builds, diagnostics, taps, delivery, params, planner, slowdown });
  checkpoints.take();
  const later = createLater({ s, put: log.put, take: log.take });
  const settler = createSettler({ s, at, parts, inputs, scan, checkpoints, judge, later, comingInstant, applyAhead, applyInputs, instant });

  return createRunApi({ later, s, at, parts, byName, paramFeed: params, composed, clockSource, header: { seed, frames, catchUp, params: options.params ?? {} }, inputs, diagnostics, builds, hashes, frameLog, planner, delivery, taps, checkpoints, scan, judge, log, settler, upcoming, instant, advance, trialBuild });
}
