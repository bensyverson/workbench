// A custom element's events (project/2026-11-27-controls-draft.md, "In a composition"; the element is a view's, and
// the events are its own part's): it speaks the targets the host's own widgets do, `wb-control` ({ control, value }), `wb-param` ({ param, value, phase }) and `wb-edit`
// ({ to, value, phase }). Each is checked against the declarations, then logged, or refused with the kit's own code:
// N013 (a Control the page lacks), N012 (a record that does not fit, or is outside the Control's declared range, the
// run's own check; a wb-control phase that is not one), H011 (a target that cannot be written), N008, N010 and N017
// (the run's refusals of a param input: a value outside its declaration, a build-time param with no build, a value the
// part does not build with), H012 (an argument's value that does not build). A `preview` plays
// and commits nothing; a `commit` (the default) also hands the session's onCommit what to write back. An argument's
// previews are built at most once a frame, the latest of each target. The session's seams come in as functions; no DOM.
//
// A wb-control (the view contract, project/2026-11-29-view-contract-draft.md; issue 0LzVlH) reaches only its own
// part's Controls: the name must be one its part's UI declares, and a shared one (not keyed, no `to`) must have a wire
// that carries it to that part. Which those are is the composed record's to say (`viewControls`, computed once by
// kit/workbench's view-controls.js), and this module looks the name up there (`reach`) and derives the answer from no wire and no UI. After the lookup it still requires the page to have the Control (`controls()`, built from the composed wires and the host's UI): a second gate, never a looser one.
//
// `judge` answers what `handle` would refuse, with no effect (issue wBZMvp): the render check asks it for every event
// a view's markup can send. The two are built from the same pieces, in the same order (`controlEvent`, `thrown`,
// `paramTarget`, `unwritable`, `editTarget`, `built`), and where `handle` logs, `judge` asks the seam that says what
// logging would refuse (`controlProblem`, `paramProblem`): so a check that passes markup the host refuses is a fault in
// one of those pieces, not a second reading of the rules.

import { RunError } from "../../run/index.js";

/** @typedef {{ code: string, severity: "error" | "warning", message: string, fix?: string }} Refusal */

/** The events a custom element may dispatch to be checked here (a view's `wb-grip` is the session's own). */
export const ELEMENT_EVENTS = Object.freeze(["wb-control", "wb-param", "wb-edit"]);

/**
 * @typedef {{
 *   controls: () => Array<{ name: string }>,
 *   reach: (part: string, view?: string) => import("../../workbench/view-controls.js").Reach | null,
 *   control: (name: string, record: Record<string, unknown>, event: { phase?: "preview" | "commit", timeStamp?: number }) => Array<{ code: string, message: string }>,
 *   controlProblem?: (name: string, record: Record<string, unknown>, event: { phase?: "preview" | "commit" }) => Error | null,
 *   setParam: (part: string, name: string, value: any) => Array<{ code: string, message: string }>,
 *   paramProblem?: (part: string, name: string, value: any) => { code: string, message: string } | null,
 *   writeProblem: (part: string, to: string) => { code: string, message: string, fix?: string } | null,
 *   declares: (part: string, name: string) => boolean,
 *   build: (part: string, to: string, value: unknown) => Record<string, any>,
 *   buildStamp?: (part: string) => unknown[],
 *   logRebuild: (part: string, record: Record<string, any>) => void,
 *   commit: (c: { part: string, to: string, value: unknown }) => void,
 *   refused: (r: Refusal) => void,
 * }} ElementSeams
 *   `buildStamp` lists what `build` reads besides its arguments (compared item by item with `===`): `judge` keeps a
 *   build's answer while it stands; without it nothing is kept.
 *   `controlProblem` and `paramProblem` say what `control` and `setParam` would refuse, with no effect (kit/page's
 *   `controlProblem`; kit/run's `run.refusal` of the param input): `judge` needs both.
 */

/** @param {string} code @param {string} message @param {string} [fix] @returns {Refusal} */
const no = (code, message, fix) => ({ code, severity: code === "H011" ? "warning" : "error", message, ...(fix ? { fix } : {}) });
/** @param {unknown} e */
const messageOf = (e) => (e instanceof Error ? e.message : String(e));
/** @param {unknown} phase */
const phaseOf = (phase) => (phase === "preview" ? "preview" : "commit");
/** Whether a detail's phase is one: none is a commit. @param {unknown} phase */
const isPhase = (phase) => phase === undefined || phase === "preview" || phase === "commit";

/** @param {ElementSeams} s */
export function createElementEvents(s) {
  /** An argument's previews waiting for the next frame, the latest of each target. @type {Map<string, { part: string, to: string, value: unknown }>} */
  const waiting = new Map();
  /** The previews that failed, said once until one builds again. */
  const failing = new Set();

  /** @param {string} part @param {string} to @param {unknown} value @param {unknown} e */
  const unbuilt = (part, to, value, e) => no("H012", `the custom element's ${to} = ${JSON.stringify(value)} of part ${part} does not build, so it is not kept: ${messageOf(e)}`, "send a value the Program accepts");
  /**
   * A part built with an argument overridden: its record, or the refusal (H012). Nothing is logged.
   * @param {string} part @param {string} to @param {unknown} value @returns {{ record: Record<string, any> } | { refusal: Refusal }}
   */
  const built = (part, to, value) => {
    try {
      const record = s.build(part, to, value);
      if (record === null || typeof record !== "object") throw new Error("its build gave no record (the Program refused the value)");
      return { record };
    } catch (e) { return { refusal: unbuilt(part, to, value, e) }; }
  };
  /** The most answers `unbuildable` keeps for a part: a bound, not a tuning. */
  const KEPT_MAX = 4096;
  /** What `judge` learned by building, by part: each target's and value's refusal (or null) under the stamp it was built at. @type {Map<string, { stamp: unknown[], answers: Map<string, Refusal | null> }>} */
  const kept = new Map();
  /** @param {string} part @param {string} to @param {unknown} value @returns {Refusal | null} */
  const refusalOf = (part, to, value) => { const b = built(part, to, value); return "refusal" in b ? b.refusal : null; };
  /**
   * Why a value does not build, for a judgment: a build is a function of the Program's text, the part's params, the
   * target and the value (the host's `buildStamp` names the first two), so its refusal, or that there was none, is
   * kept while the stamp stands, and a check that sends the same value again on every frame builds it once. The record
   * is not kept: nothing here reads it. `handle` never reads this: what it builds is logged.
   * @param {string} part @param {string} to @param {unknown} value @returns {Refusal | null}
   */
  const unbuildable = (part, to, value) => {
    if (!s.buildStamp) return refusalOf(part, to, value);
    const stamp = s.buildStamp(part);
    let k = kept.get(part);
    if (!k || k.stamp.length !== stamp.length || k.stamp.some((x, i) => x !== stamp[i])) kept.set(part, k = { stamp, answers: new Map() });
    const key = `${to}\n${typeof value}\n${JSON.stringify(value) ?? String(value)}`;
    let answer = k.answers.get(key);
    if (answer === undefined) {
      answer = refusalOf(part, to, value);
      if (k.answers.size >= KEPT_MAX) k.answers.clear();
      k.answers.set(key, answer);
    }
    return answer;
  };
  /** Builds and logs a part with an argument overridden; the refusal, or null. @param {string} part @param {string} to @param {unknown} value */
  const rebuild = (part, to, value) => {
    const b = built(part, to, value);
    if ("refusal" in b) return b.refusal;
    try {
      s.logRebuild(part, b.record);
      failing.delete(`${part} ${to}`);
      return null;
    } catch (e) { return unbuilt(part, to, value, e); }
  };

  /**
   * Why a param event names no target or carries no param value, or null: a param the Program does not declare is no
   * target (one it declares but cannot write back still plays).
   * @param {string} part @param {string} name @param {unknown} value @returns {Refusal | null}
   */
  const paramTarget = (part, name, value) => {
    if (!s.declares(part, name)) return no("H011", `a custom element's wb-param names ${name}, and part ${part}'s Program declares no param '${name}'`, "name a param the Program declares");
    if (typeof value !== "number" && typeof value !== "string" && typeof value !== "boolean") return no("N008", `a custom element's wb-param ${name} = ${JSON.stringify(value)} is not a param value (a number, a string or a boolean)`);
    return null;
  };
  /** A param's commit that plays and cannot be written back, from why its target cannot be written. @param {string} name @param {{ message: string, fix?: string } | null} problem @returns {Refusal | null} */
  const unwritable = (name, problem) => (problem ? no("H011", `the custom element's wb-param ${name} plays, and cannot be written back: ${problem.message}`, problem.fix) : null);
  /** Why a wb-edit's target is no argument that can be written, or null. @param {string} part @param {unknown} target @returns {Refusal | null} */
  const editTarget = (part, target) => {
    const to = String(target);
    const problem = to.startsWith("arg.") ? s.writeProblem(part, to) : { code: "H011", message: `the target ${JSON.stringify(target)} is neither "param.<name>" nor "arg.<address>"` };
    return problem ? no("H011", `a custom element's wb-edit of part ${part}: ${problem.message}`, problem.fix) : null;
  };
  /**
   * The refusals an error from the page's `control` is answered with: a RunError's own, else H011 or H012 by its
   * text, else N012.
   * @param {unknown} name @param {unknown} e @returns {Refusal[]}
   */
  const thrown = (name, e) => {
    if (e instanceof RunError) return e.diagnostics.map((x) => no(x.code, x.message));
    const m = messageOf(e);
    const code = /^H01[12] /.test(m) ? m.slice(0, 4) : "N012";
    return [no(code, `a custom element's wb-control ${name}: ${code === "N012" ? m : m.slice(5)}`)];
  };

  /** @param {string} part @param {string} name @param {unknown} value @param {"preview" | "commit"} phase @returns {Refusal[]} */
  function param(part, name, value, phase) {
    const to = `param.${name}`;
    const target = paramTarget(part, name, value);
    if (target) return [target];
    // read before the param is set: a build-time param's rebuild changes the record the target is looked up in
    const unwritten = unwritable(name, s.writeProblem(part, to));
    const refused = s.setParam(part, name, value);
    if (refused.length) return refused.map((d) => no(d.code, d.message));
    if (phase === "preview") return [];
    if (unwritten) return [unwritten];
    s.commit({ part, to, value });
    return [];
  }
  /** What `param` would refuse, with no effect. @param {string} part @param {string} name @param {unknown} value @param {"preview" | "commit"} phase @returns {Refusal[]} */
  function judgeParam(part, name, value, phase) {
    const target = paramTarget(part, name, value);
    if (target) return [target];
    if (!s.paramProblem) throw new TypeError("judging a view's event needs the paramProblem seam: what setParam would refuse");
    const refused = s.paramProblem(part, name, value);
    if (refused) return [no(refused.code, refused.message)];
    const unwritten = phase === "preview" ? null : unwritable(name, s.writeProblem(part, `param.${name}`));
    return unwritten ? [unwritten] : [];
  }

  /**
   * The page Control a view of `part` names with `name`, or why it reaches none (N013): looked up in the view's reach,
   * the composed record's `viewControls` (each name its part's UI declares, with the page Control it plays, or null
   * when no wire carries it). `view` is the view's name when the sender gave it; every view of a part has one reach.
   * @param {string} part @param {unknown} name @param {string} [view] @returns {{ control: string } | { refusal: Refusal }}
   */
  function viewControl(part, name, view) {
    const reach = s.reach(part, view);
    const sent = `a view of part ${part} sent a wb-control`;
    if (reach === null) {
      const lacks = view === undefined ? `the composed record lists no view of part ${part}` : `the composed record lists no view ${part}.view.${view}`;
      return { refusal: no("N013", `${sent} naming the Control ${JSON.stringify(name)}, and ${lacks}, so it reaches none of the page's Controls`) };
    }
    const has = `part ${part}'s UI declares ${Object.keys(reach).join(", ") || "none"}`;
    if (typeof name !== "string" || !Object.hasOwn(reach, name)) {
      return { refusal: no("N013", `${sent} naming the Control ${JSON.stringify(name)}, which its part's UI does not declare: ${has} (a view reaches only its own part's Controls, each by the name the UI declares it with)`) };
    }
    const control = reach[name];
    if (typeof control === "string") return { control };
    const input = `<${part}>.in.${name}`;
    return { refusal: no("N013", `no wire carries it to ${part} from the page (${input} is hidden, or fed by another wire): ${sent} for the Control ${name}, which its part's UI declares: ${has}, and a view plays one of them only while the page plays it into its own part`, `to play it, remove from the workbench file what takes it away: .hide(${input}), or the wire into ${input} from a part's output or another part's Control`) };
  }

  /**
   * A wb-control's detail with its Control named as the page names it, or why it reaches no Control or carries no
   * record: the view's own reach (`viewControl`, N013), a phase that is not one (N012), a Control the page lacks (N013),
   * a value that is no record (N012).
   * @param {any} d @param {string} part @param {string} [view] @returns {{ d: any } | { refusals: Refusal[] }}
   */
  function controlEvent(d, part, view) {
    const own = viewControl(part, d.control, view);
    if ("refusal" in own) return { refusals: [own.refusal] };
    d = { ...d, control: own.control };
    if (!isPhase(d.phase)) return { refusals: [no("N012", `a custom element's wb-control ${JSON.stringify(d.control)} sent the phase ${JSON.stringify(d.phase)}, and a phase is "preview" or "commit" (the default), so it is not logged`)] };
    if (!s.controls().some((c) => c.name === d.control)) return { refusals: [no("N013", `a custom element's wb-control names the Control ${JSON.stringify(d.control)}, which the page lacks: its Controls are ${s.controls().map((c) => c.name).join(", ") || "none"}`)] };
    if (d.value === null || typeof d.value !== "object" || Array.isArray(d.value)) return { refusals: [no("N012", `a custom element's wb-control ${d.control} sent ${JSON.stringify(d.value)}, and a Control's value is its record (an object)`)] };
    return { d };
  }

  return {
    /**
     * One event a view's element dispatched (its `type` and `detail`): the refusals, empty when it was taken. `part` is
     * the part whose view sent it (the view contract). A
     * view names a Control as its part's UI declares it, and reaches no other (`viewControl`, N013); `view` is its name.
     * A `time` in a wb-control's detail is the DOM time of the gesture that caused it, which the page stamps from; one that
     * is not a finite number is no time (a NaN stamp would stand before every later one), so it is stamped at receipt.
     * @param {string} type @param {any} detail @param {string} part @param {string} [view] @returns {Refusal[]}
     */
    handle(type, detail, part, view) {
      const d = detail ?? {};
      const phase = phaseOf(d.phase);
      if (type === "wb-control") {
        const event = controlEvent(d, part, view);
        if ("refusals" in event) return event.refusals;
        const c = event.d;
        try { return s.control(c.control, c.value, { phase, ...(Number.isFinite(c.time) ? { timeStamp: c.time } : {}) }).map((x) => no(x.code, x.message)); } catch (e) { return thrown(c.control, e); }
      }
      if (type === "wb-param") return param(part, String(d.param), d.value, phase);
      if (type === "wb-edit") {
        const to = String(d.to);
        if (to.startsWith("param.")) return param(part, to.slice(6), d.value, phase);
        const target = editTarget(part, d.to);
        if (target) return [target];
        if (phase === "preview") { waiting.set(`${part} ${to}`, { part, to, value: d.value }); return []; }
        waiting.delete(`${part} ${to}`);
        const refused = rebuild(part, to, d.value);
        if (refused) return [refused];
        s.commit({ part, to, value: d.value });
        return [];
      }
      return [];
    },
    /**
     * What `handle` would refuse for the same event, with no effect: nothing is logged, set, built into the run or
     * committed, and no preview is left waiting. Empty when the host would take it. The same checks in the same order,
     * with the seams that say what logging would refuse (`controlProblem`, `paramProblem`) where `handle` logs. An
     * argument's commit is built (`built`), as `handle` builds it; its preview is not, as `handle` only queues it.
     * @param {string} type @param {any} detail @param {string} part @param {string} [view] @returns {Refusal[]}
     */
    judge(type, detail, part, view) {
      const d = detail ?? {};
      const phase = phaseOf(d.phase);
      if (type === "wb-control") {
        const event = controlEvent(d, part, view);
        if ("refusals" in event) return event.refusals;
        if (!s.controlProblem) throw new TypeError("judging a view's event needs the controlProblem seam: what control would throw");
        const e = s.controlProblem(event.d.control, event.d.value, { phase });
        return e ? thrown(event.d.control, e) : [];
      }
      if (type === "wb-param") return judgeParam(part, String(d.param), d.value, phase);
      if (type === "wb-edit") {
        const to = String(d.to);
        if (to.startsWith("param.")) return judgeParam(part, to.slice(6), d.value, phase);
        const target = editTarget(part, d.to);
        if (target) return [target];
        if (phase === "preview") return [];
        const refused = unbuildable(part, to, d.value);
        return refused ? [refused] : [];
      }
      return [];
    },
    /** Forgets the previews waiting, logging nothing: the run moved under them. */
    drop() { waiting.clear(); },
    /** Builds what the previews left waiting: the session calls it once a frame. A failure is said once, with its own code (`refused`). */
    flush() {
      const all = [...waiting.values()];
      waiting.clear();
      for (const w of all) {
        const r = rebuild(w.part, w.to, w.value);
        const key = `${w.part} ${w.to}`;
        if (r && !failing.has(key)) { failing.add(key); s.refused(r); }
      }
    },
  };
}
