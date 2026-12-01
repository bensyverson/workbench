// A rebuild between instants: the trial of one, which changes nothing, and putting a trial in force. The param judge
// asks the trial of a record a build-time edit gave; the scheduler applies rebuild and build-time param inputs here.

import { qText } from "../define/rational.js";
import { clockOf } from "../define/runtime.js";
import { partKey, nextRevision, buildEvent } from "../build/index.js";
import { compilePart } from "./compile.js";
import { runInit, defaults } from "./part.js";
import { outsideWires, OUTSIDE } from "./outside.js";
import { tickProblem } from "./clock.js";
import { memberData, unbacked, unbackedProblem } from "./members.js";

/** @import { Q } from "../define/rational.js" */
/** @import { Part } from "./part.js" */
/** @import { Wire } from "./wires.js" */
/** @import { RunState } from "./scheduler.js" */
/** @import { Place } from "./instants.js" */

/**
 * A trial of a rebuild (trialBuild): why the record cannot be put in force, or what puts it in force: the same build
 * under a new record (`same`), or a new one with its plan and its init's state.
 * @typedef {{ ok: false, diagnostics: Array<{ code?: string, message: string }> }
 *   | { ok: true, same: true, after: { key: string, record: Record<string, any>, kernels: any }, params: Record<string, unknown>, unset: string[] }
 *   | { ok: true, same: false, after: { key: string, record: Record<string, any>, kernels: any }, next: Pick<Part, "record" | "compiled" | "clock" | "key" | "content" | "revision" | "rng" | "params">, planned: { plan: import("./replan.js").Plan, moved: import("./replan.js").Moved[] }, init: { state: any }, unset: string[] }} Started
 */

/**
 * @param {object} deps
 * @param {RunState} deps.s @param {Place} deps.at @param {Wire[]} deps.wires @param {Map<string, Wire>} deps.wireTo
 * @param {Set<string>} deps.fed  the inputs a wire feeds, "<part>.<input>"
 * @param {import("../build/event.js").BuildEvent[]} deps.builds
 * @param {(to: import("../workbench/members.js").To) => any} deps.namedPort
 * @param {import("../workbench/clock.js").ClockSource} deps.clockSource
 * @param {ReturnType<typeof import("./replan.js").createPlanner>} deps.planner
 * @param {ReturnType<typeof import("./delivery.js").createDelivery>} deps.delivery
 * @param {ReturnType<typeof import("./held.js").createHeld>} deps.held  gives a restarted part its state Controls' last records
 * @param {import("./log.js").Entry[]} deps.inputs  the log
 * @param {ReturnType<typeof import("./param-wires.js").createParamFeed>} deps.params
 * @param {(d: Omit<import("./codes.js").RunDiagnostic, "severity"> & { severity?: "error" | "warning" }) => void} deps.report
 * @param {(p: Part, s: any, values: Record<string, unknown>) => void} deps.commitState
 * @param {boolean} deps.dev @param {boolean} [deps.alone]  the composed record is an example run alone
 */
export function createRebuild({ s, at, wires, wireTo, fed, builds, namedPort, clockSource, planner, delivery, held, inputs, params, report, commitState, dev, alone }) {
  /**
   * Why a rebuild to `compiled` cannot keep the composition's wires: a wire on a member the new record lacks (S111), or
   * a new required member of an input family that no wire feeds (S113). The workbench check refuses the same. In an
   * example run alone such a member reads its seam type's zero (compile.js), so only one with no zero is refused.
   * @param {Part} p @param {import("./compile.js").Compiled} compiled
   */
  function memberProblems(p, compiled) {
    const out = [];
    for (const w of wires) {
      if (w.from.part === OUTSIDE) continue;
      const gone = w.to.part === p.name && !compiled.ports.in[w.to.port] ? `${p.name} has no input '${w.to.port}'` : w.from.part === p.name && !compiled.ports.out[w.from.port] ? `${p.name} has no output '${w.from.port}'` : null;
      if (gone) out.push({ code: "S111", message: `${w.text}: with this record ${gone}, and the wire is on it` });
    }
    for (const i of Object.values(compiled.ports.in)) if (i.of && i.required && i.default === undefined && !fed.has(`${p.name}.${i.name}`)) out.push({ code: "S113", message: `with this record the required input ${p.name}.in.${i.name} has no wire` });
    return out;
  }

  /**
   * What a rebuild of `p` to `record` would put in force, with nothing changed: the record compiled, clocked and
   * keyed, and, when its key is not the one in force, every wire's conversions planned again and init run on a trial
   * copy. Not ok when it does not lower, its clock does not read, the plan fails, or init throws or returns a state
   * that does not fit. `edit` is the param values the rebuild sets (a param input's), which `$` holds from it on;
   * `unset` names the params whose values it no longer holds as set (a rebuild input's).
   * @param {Part} p @param {Record<string, any>} record @param {{ content?: string | null } | null} pkg @param {Record<string, unknown>} [edit] @param {string[]} [unset]
   * @returns {Started}
   */
  function trialBuild(p, record, pkg, edit, unset = []) {
    const compiled = compilePart(p.runtime, record, namedPort, { alone });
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
    const $ = params.after(p, record, edit, unset);
    // the same key is the same build, but the record is still the one in force: what the key leaves out (its reads,
    // a param's value) is what run.composed and the next param input read
    if (key === p.key) return { ok: true, after, same: true, params: $, unset };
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
    return { ok: true, after, same: false, next, planned, init: r, unset };
  }

  /**
   * A rebuild between instants: the new record compiled and keyed; the revision bumps only when the key changes,
   * when init runs again; the Event queues are kept. A failed rebuild (one that does not lower, whose clock does not
   * read, or whose init throws or returns a state that does not fit) keeps the previous revision running, its params
   * included, and returns its diagnostics; null when it is in force.
   * @param {Part} p @param {Record<string, any>} record @param {any} trigger @param {{ content?: string | null } | null} pkg
   * @param {Q} before  the instant it lands before (when no part is due, its stamp)
   * @param {Record<string, unknown>} [edit]  the param values it sets @param {Started} [kept]  its trial, made when its input was logged and nothing has changed since
   * @param {string[]} [unset]  the rebuild input's
   * @returns {Array<{ code?: string, message: string }> | null}
   */
  function rebuild(p, record, trigger, pkg, before, edit, kept, unset) {
    const boundary = { after: at.lastT ? qText(at.lastT) : null, before: qText(before) };
    const input = s.cursor - 1; // the log position of the input being applied
    const consumers = wires.filter((w) => w.from.part === p.name).map((w) => `${w.to.part}.in.${w.to.port}`);
    const was = { key: p.key, revision: p.revision, record: p.record, kernels: p.compiled.sources };
    const unbackedWas = new Set(unbacked(p.compiled).map((o) => o.name));
    const t = kept ?? trialBuild(p, record, pkg, edit, unset);
    if (!t.ok) { builds.push(buildEvent({ part: p.name, boundary, trigger, before: was, after: null, consumers, diagnostics: t.diagnostics, input })); return t.diagnostics; }
    s.changes++;
    // only now that the record is in force is an unset value no longer a set one
    params.unset(p.name, t.unset);
    if (t.same) { builds.push(buildEvent({ part: p.name, boundary, trigger, before: was, after: t.after, consumers, input })); p.params = t.params; p.record = record; return null; }
    builds.push(buildEvent({ part: p.name, boundary, trigger, before: was, after: t.after, consumers, input, edges: t.planned.moved }));
    Object.assign(p, t.next, { lastFrameT: null, rebuilt: true, snapT: null, stopped: false, stoppedBy: null });
    // a member the record adds with no part behind it is warned of, as one the run started with is
    for (const o of unbacked(p.compiled)) if (!unbackedWas.has(o.name)) report({ ...unbackedProblem(p.name, p.dialect, o), severity: "warning", part: p.name, T: qText(before), revision: p.revision });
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
      report({ ...memberData(p.compiled, w.to.port), code: "N001", severity: "warning", message: `${w.text}: the record now in force has no such member, so ${n === 1 ? "1 record that waited for it was" : `${n} records that waited for it were`} dropped`, part: p.name, T: qText(before), revision: p.revision });
    }
    s.revision++;
    commitState(p, t.init.state, defaults(p));
    // init reset what the part took from its Controls: each one's last record comes back, as a live record would
    held.redeliver(p, inputs[input].T, input);
    return null;
  }

  return { trialBuild, rebuild };
}
