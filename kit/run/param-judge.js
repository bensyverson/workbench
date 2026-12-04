// The one judge of a param input: whether it fits a record that can be in force at its stamp, and whether the part
// builds and starts with it (`refusal`). The log asks it before it adds an input and run.refusal asks it with nothing
// added; the scheduler asks its parts again as an input applies. It keeps the record and the trial it made for an input
// being logged, and a question's answers. For an input put in force at once its answer is exact on a settled run, which
// settle.js makes it ask of.

import { cmp, qText } from "../define/rational.js";
import { needsRebuild, misfit } from "../define/params.js";
import { overriddenBy } from "../define/index.js";
import { canonical } from "../build/index.js";
import { RunError } from "./codes.js";
import { running } from "./instants.js";

/** @import { Q } from "../define/rational.js" */
/** @import { Part } from "./part.js" */
/** @import { Entry } from "./log.js" */
/** @import { RunOptions, RunState } from "./scheduler.js" */
/** @import { Started } from "./rebuild.js" */

/**
 * The most answers run.refusal keeps for one part before it starts over: a bound, not a tuning. Starting over drops
 * them all, so a check that asks about more values than this at every frame builds each one at every frame: the
 * bound is above what a view asks (128 range inputs of 511 steps), and an answer is a short key and a code.
 */
const JUDGED_MAX = 65536;

/**
 * @param {object} deps
 * @param {RunState} deps.s @param {Part[]} deps.parts @param {Map<string, Part>} deps.byName
 * @param {Entry[]} deps.inputs  the log
 * @param {"nominal" | "display"} deps.frames @param {RunOptions} deps.options
 * @param {() => Q | null} deps.nextInstant
 * @param {(p: Part, record: Record<string, any>, pkg: { content?: string | null } | null, edit?: Record<string, unknown>) => Started} deps.trialBuild
 * @param {ReturnType<typeof import("./param-wires.js").createParamFeed>} deps.params
 */
export function createParamJudge({ s, parts, byName, inputs, frames, options, nextInstant, trialBuild, params }) {
  /**
   * The record each param input was built to when it was judged, with the params and record it was built under: the
   * input applies that record when both still stand, so a value is built once, not once to judge it and once to apply
   * it. `trial` is that record's start (trialBuild), when it was tried as the input was logged, and `mark` the
   * run's `changes` then: the input commits that trial when nothing has changed since. Read once (a rewind builds
   * again).
   * @type {WeakMap<Entry, { params: Record<string, unknown>, record: Record<string, any>, built: Record<string, any>, trial?: Started, mark?: number }>}
   */
  let trials = new WeakMap();
  /**
   * What run.refusal learned from the host's build, by part: each value's answer under the params and record it was
   * asked under, so a judge that asks about every value an input can send at every frame builds each once. It
   * stands only while those two do and nothing but frames is logged, and only a question reads it: an input that is
   * logged is always built. An answer that started the record (`started`) read more than the build did, and stands
   * only while that does too (startMark).
   * @type {Map<string, { params: Record<string, unknown>, record: Record<string, any>, built: Map<string, { code: string, why: string } | null>, started: Map<string, { code: string, why: string } | null>, mark: string }>}
   */
  let judged = new Map();

  /**
   * The records that can be in force for `p` at the log position `i`: its record now, and the record of each rebuild
   * of it logged before `i` and not yet applied (a rebuild can fail and keep the record before it, so any of them can
   * be the one). Null when one is not knowable before it applies: a build-time param edit of `p` before `i`, whose
   * record only the host's build gives.
   * @param {Part} p @param {number} i @returns {Array<Record<string, any>> | null}
   */
  function recordsAt(p, i) {
    const records = [p.record];
    for (let k = s.cursor; k < i; k++) {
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
    if (kept && kept.params === p.params && kept.record === p.record) return { record: kept.built, ...(kept.trial && kept.mark === s.changes ? { trial: kept.trial } : {}) };
    /** @type {Record<string, any>} */
    let built;
    try {
      const params = { ...p.params, [name]: e.value };
      // from the text in force now, which a text edit applied before this input moved
      // with the argument edits the record in force was built with, which the build keeps where it still can
      const held = overriddenBy(p.record);
      const more = { ...(s.edited ? { text: s.edited.text } : {}), ...(held ? { args: held.args, from: held } : {}) };
      built = Object.keys(more).length ? options.build(p.name, params, more) : options.build(p.name, params);
      if (built === null || typeof built !== "object") throw new Error("its build gave no record");
    } catch (x) {
      return { code: "N017", why: `${p.name}.$.${name} is read at build time, and ${p.name} does not build with ${JSON.stringify(e.value)}: ${x instanceof Error ? x.message : String(x)}` };
    }
    if (!start) { trials.set(e, { params: p.params, record: p.record, built }); return { record: built }; }
    const trial = trialBuild(p, built, null, { [name]: e.value });
    if (!trial.ok) return unstarted(p, e, trial.diagnostics);
    trials.set(e, { params: p.params, record: p.record, built, trial, mark: s.changes });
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
   * Why a param input is refused before it is logged at position `i`, or null. It is refused when it cannot apply under any record that can be in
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
   * earlier stamp is not seen, and the edit is judged again as it applies. For a `question` (run.refusal) the build's
   * answer is kept and read again (`judged`); `atOnce` says the input is put in force as it is logged (inputNow), so no
   * frame can be logged before it.
   * @param {Entry} e @param {number} i @param {{ question?: boolean, atOnce?: boolean }} [how] @returns {RunError | null}
   */
  function refusal(e, i, { question = false, atOnce = false } = {}) {
    const p = /** @type {Part} */ (byName.get(e.part ?? ""));
    const records = recordsAt(p, i);
    if (!records) return null;
    const misfits = records.map((r) => paramMisfit(p, e, r));
    // named by the record the log promises: the last rebuild's
    const last = misfits.at(-1);
    const no = (/** @type {{ code: string, why: string }} */ b) => new RunError([{ code: b.code, part: p.name, message: `a param input at ${qText(e.T)}: ${b.why}, so it is not logged and the run is unchanged` }]);
    if (last && misfits.every(Boolean)) return no(last);
    // a wire's own input is never built or started here: the feed that made it built it after its instant
    // (param-wires.js), and it is started as it applies, so one whose record does not start is logged and noted. A
    // run from that log hands the entry here before any instant, where a trial would refuse what the live run logged
    if (last || e.wire) return null;
    for (let k = s.cursor; k < i; k++) if (inputs[k].part === p.name && (inputs[k].kind === "param" || inputs[k].kind === "rebuild")) return null;
    const quiet = nothingBefore(e, i, atOnce);
    if (params.sets(p.name) && !quiet) return null;
    const b = question ? judgedBuild(p, e, quiet) : paramBuild(p, e, quiet);
    return b && "code" in b ? no(b) : null;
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
    for (let k = s.cursor; k < i; k++) if (inputs[k].kind === "param" || inputs[k].kind === "rebuild") return false;
    const T = nextInstant();
    if (T && cmp(T, e.T) < 0) return false;
    return atOnce || !(frames === "display" && parts.some((x) => x.clock.kind === "frame" && running(x)) && cmp(s.now, e.T) < 0);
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
  const startMark = (p) => `${p.rng.join()} ${s.revision}`;

  /**
   * Runs `fn` with no kept record, trial or answer, and puts these back after: what a fork of the run judges and
   * applies is not the run's, and must neither read what is kept for it nor use it up (settle.js).
   * @template T @param {() => T} fn @returns {T}
   */
  function apart(fn) {
    const kept = { trials, judged };
    trials = new WeakMap(); judged = new Map();
    try { return fn(); } finally { ({ trials, judged } = kept); }
  }

  return {
    refusal, apart, paramMisfit, paramBuild, unstarted, memberLater,
    /** The input's kept record and trial have been read: an input applies once. @param {Entry} e */
    applied(e) { trials.delete(e); },
    /** Drops every question's answer: an input was logged, or a rewind. */
    forget() { judged.clear(); },
  };
}
