// A custom element stage's events (project/2026-11-27-controls-draft.md, "In a composition"): it speaks the targets the
// host's own widgets do, `wb-control` ({ control, value }), `wb-param` ({ param, value, phase }) and `wb-edit`
// ({ to, value, phase }). Each is checked against the declarations, then logged, or refused with the kit's own code:
// N013 (a Control the page lacks), N012 (a record that does not fit, or is outside the Control's declared range, the
// run's own check; a wb-control phase that is not one), H011 (a target that cannot be written), N008 (a
// param value outside its declaration, the run's), H012 (an argument's value that does not build). A `preview` plays
// and commits nothing; a `commit` (the default) also hands the session's onCommit what to write back. An argument's
// previews are built at most once a frame, the latest of each target. The session's seams come in as functions; no DOM.
//
// A view's wb-control (the view contract, project/2026-11-29-view-contract-draft.md; issue 0LzVlH) reaches only its own
// part's Controls: the name must be one its part's UI declares, and a shared one (not keyed, no `to`) must have a wire
// that carries it to that part. Which those are is the composed record's to say (`viewControls`, computed once by
// kit/compose's view-controls.js), and this module looks the name up there (`reach`) and derives the answer from no wire and no UI. After the lookup it still requires the page to have the Control (`controls()`, built from the composed wires and the host's UI): a second gate, never a looser one.
// A stage's (no `of` part) names a page Control, shared by name (the 2026-11-27 ruling).

/** @typedef {{ code: string, severity: "error" | "warning", message: string, fix?: string }} Refusal */

/** The events a custom element stage may dispatch. */
export const ELEMENT_EVENTS = Object.freeze(["wb-control", "wb-param", "wb-edit"]);

/**
 * @typedef {{
 *   shown: () => string,
 *   controls: () => Array<{ name: string }>,
 *   reach?: (part: string, view?: string) => import("../../compose/view-controls.js").Reach | null,
 *   control: (name: string, record: Record<string, unknown>, event: { phase?: "preview" | "commit", timeStamp?: number }) => Array<{ code: string, message: string }>,
 *   setParam: (part: string, name: string, value: any) => Array<{ code: string, message: string }>,
 *   writeProblem: (part: string, to: string) => { code: string, message: string, fix?: string } | null,
 *   declares: (part: string, name: string) => boolean,
 *   build: (part: string, to: string, value: unknown) => Record<string, any>,
 *   logRebuild: (part: string, record: Record<string, any>) => void,
 *   commit: (c: { part: string, to: string, value: unknown }) => void,
 *   refused: (r: Refusal) => void,
 * }} ElementSeams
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

  /** Builds and logs a part with an argument overridden; the refusal, or null. @param {string} part @param {string} to @param {unknown} value */
  const rebuild = (part, to, value) => {
    try {
      const record = s.build(part, to, value);
      if (record === null || typeof record !== "object") throw new Error("its build gave no record (the Program refused the value)");
      s.logRebuild(part, record);
      failing.delete(`${part} ${to}`);
      return null;
    } catch (e) {
      return no("H012", `the custom element's ${to} = ${JSON.stringify(value)} of part ${part} does not build, so it is not kept: ${messageOf(e)}`, "send a value the Program accepts");
    }
  };

  /** @param {string} part @param {string} name @param {unknown} value @param {"preview" | "commit"} phase @returns {Refusal[]} */
  function param(part, name, value, phase) {
    const to = `param.${name}`;
    // a param the Program does not declare is no target; one it declares but cannot write back still plays
    if (!s.declares(part, name)) return [no("H011", `a custom element's wb-param names ${name}, and part ${part}'s Program declares no param '${name}'`, "name a param the Program declares")];
    const problem = s.writeProblem(part, to);
    if (typeof value !== "number" && typeof value !== "string" && typeof value !== "boolean") return [no("N008", `a custom element's wb-param ${name} = ${JSON.stringify(value)} is not a param value (a number, a string or a boolean)`)];
    const refused = s.setParam(part, name, value);
    if (refused.length) return refused.map((d) => no(d.code, d.message));
    if (phase === "preview") return [];
    if (problem) return [no("H011", `the custom element's wb-param ${name} plays, and cannot be written back: ${problem.message}`, problem.fix)];
    s.commit({ part, to, value });
    return [];
  }

  /**
   * The page Control a view of `part` names with `name`, or why it reaches none (N013): looked up in the view's reach,
   * the composed record's `viewControls` (each name its part's UI declares, with the page Control it plays, or null
   * when no wire carries it). `view` is the view's name when the sender gave it; every view of a part has one reach.
   * @param {string} part @param {unknown} name @param {string} [view] @returns {{ control: string } | { refusal: Refusal }}
   */
  function viewControl(part, name, view) {
    const reach = s.reach?.(part, view) ?? null;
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
    return { refusal: no("N013", `${sent} for the Control ${name}, which its part's UI declares, and no wire carries it to ${part}: ${has}, and a view plays one of them only once the glue wires it from the page to its own part`, `wire it in the glue: .wire(page.out.${name}, <${part}>.in.${name})`) };
  }

  return {
    /**
     * One event a custom element dispatched (its `type` and `detail`): the refusals, empty when it was taken. `of` is
     * the part whose view sent it (the view contract); without it the event is the shown part's, as a stage's is. A
     * view names a Control as its part's UI declares it, and reaches no other (`viewControl`, N013); `view` is its name.
     * A `time` in a wb-control's detail is the DOM time of the gesture that caused it, which the page stamps from; one that
     * is not a finite number is no time (a NaN stamp would stand before every later one), so it is stamped at receipt.
     * @param {string} type @param {any} detail @param {string} [of] @param {string} [view] @returns {Refusal[]}
     */
    handle(type, detail, of, view) {
      let d = detail ?? {};
      const phase = phaseOf(d.phase);
      const part = of ?? s.shown();
      if (type === "wb-control") {
        if (of !== undefined) {
          const own = viewControl(of, d.control, view);
          if ("refusal" in own) return [own.refusal];
          d = { ...d, control: own.control };
        }
        if (!isPhase(d.phase)) return [no("N012", `a custom element's wb-control ${JSON.stringify(d.control)} sent the phase ${JSON.stringify(d.phase)}, and a phase is "preview" or "commit" (the default), so it is not logged`)];
        if (!s.controls().some((c) => c.name === d.control)) return [no("N013", `a custom element's wb-control names the Control ${JSON.stringify(d.control)}, which the page lacks: its Controls are ${s.controls().map((c) => c.name).join(", ") || "none"}`)];
        if (d.value === null || typeof d.value !== "object" || Array.isArray(d.value)) return [no("N012", `a custom element's wb-control ${d.control} sent ${JSON.stringify(d.value)}, and a Control's value is its record (an object)`)];
        try { return s.control(d.control, d.value, { phase, ...(Number.isFinite(d.time) ? { timeStamp: d.time } : {}) }).map((x) => no(x.code, x.message)); } catch (e) {
          const m = messageOf(e);
          const code = /^H01[12] /.test(m) ? m.slice(0, 4) : "N012";
          return [no(code, `a custom element's wb-control ${d.control}: ${code === "N012" ? m : m.slice(5)}`)];
        }
      }
      if (type === "wb-param") return param(part, String(d.param), d.value, phase);
      if (type === "wb-edit") {
        const to = String(d.to);
        if (to.startsWith("param.")) return param(part, to.slice(6), d.value, phase);
        const problem = to.startsWith("arg.") ? s.writeProblem(part, to) : { code: "H011", message: `the target ${JSON.stringify(d.to)} is neither "param.<name>" nor "arg.<address>"` };
        if (problem) return [no("H011", `a custom element's wb-edit of part ${part}: ${problem.message}`, problem.fix)];
        if (phase === "preview") { waiting.set(`${part} ${to}`, { part, to, value: d.value }); return []; }
        waiting.delete(`${part} ${to}`);
        const refused = rebuild(part, to, d.value);
        if (refused) return [refused];
        s.commit({ part, to, value: d.value });
        return [];
      }
      return [];
    },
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
