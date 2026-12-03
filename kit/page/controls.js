// The page's Controls, as createPage lists and plays them (project/2026-11-27-controls-draft.md, requirements 1, 2
// and 8): the wired page Controls, then each part's part-local ones, a keyed one's instances for the record in force,
// and a change from an on-screen form or a custom element, logged as a page input, previewed through its target, or
// committed for the host to write back. The page's own seams (its parts' UIs, the compiled records, the write problem,
// the preview and the log) come in as functions, so this block holds no run of its own.

import { PAGE, isPagePart, scopedName } from "../workbench/page.js";
import { roundNumber } from "./round.js";
import { PREVIEW } from "./preview.js";
import { RunError, controlRangeProblem, controlSeamProblem, controlInputProblem } from "../run/index.js";

/** @typedef {import("./codes.js").PageDiagnostic} PageDiagnostic */
/**
 * What the Controls block takes from the page: the composed record; the wired page Controls (the composed page's
 * `controls` that some wire takes); a part's UI and its compiled UI for the record in force; why a target cannot be
 * written; a preview of a target (how it is logged: preview.js's PREVIEW, `CHECK` a commit checked, logging nothing); why a target cannot be checked for lack of
 * a build (optional); the page's input log;
 * its diagnostics, and taking one back; and the run's T as text.
 * @typedef {{
 *   composed: any,
 *   controls: Record<string, any>,
 *   uiOfPart: (part: string) => any,
 *   compiledOf: (part: string) => any,
 *   writeProblem: (part: string, to: string) => { code: string, message: string, fix?: string } | null,
 *   preview: (part: string, to: string, value: unknown, what: string, how?: import("./preview.js").PreviewMode) => boolean,
 *   buildProblem?: (to: string) => string | null,
 *   logInput: (e: Record<string, any>, event?: { timeStamp?: number }) => unknown,
 *   report: (d: PageDiagnostic) => void,
 *   retract?: (d: PageDiagnostic) => void,
 *   now: () => string,
 * }} ControlSeams
 */

/** @param {ControlSeams} seams */
export function createControls(seams) {
  const { composed, controls, uiOfPart, compiledOf, writeProblem, preview, buildProblem, logInput, report, retract = () => {}, now } = seams;
  /**
   * The H011 listed for each Control (or keyed instance) that cannot write back, so one is one diagnostic while it
   * lasts; one that can again takes its own back. @type {Map<string, { text: string, d: PageDiagnostic }>}
   */
  const said = new Map();
  /**
   * The part whose UI declares a page Control, and that UI: a part's own Control's part (kit/workbench names it
   * `<part>.<control>`), else the first part that shares a shared one, which a wire takes it into: any other part's
   * declaration of the name may differ.
   * @param {string} name @param {Record<string, any>} c
   */
  const ownerOf = (name, c) => {
    if (typeof c.part === "string") { const ui = uiOfPart(c.part); return ui ? { part: c.part, ui } : null; }
    for (const part of sharersOf(name)) {
      const ui = uiOfPart(part);
      const declared = ui?.controls?.[name];
      if (ui && declared && !declared.local) return { part, ui };
    }
    return null;
  };
  /** The parts a wire takes a shared Control into, in the order of the parts. @param {string} name @returns {string[]} */
  const sharersOf = (name) => composed.parts.filter((/** @type {any} */ cp) => !isPagePart(cp) && composed.wires.some((/** @type {{ from: string, to: string }} */ w) => w.from === `${PAGE}.out.${name}` && w.to.startsWith(`${cp.name}.in.`))).map((/** @type {any} */ cp) => cp.name);
  /** Why a Control's target cannot be written, reported once as H011, or null. @param {string} part @param {string} what @param {string} to */
  const controlProblem = (part, what, to) => {
    const d = writeProblem(part, to);
    const key = JSON.stringify([part, what]);
    const was = said.get(key);
    if (d) {
      const text = `the Control ${what} of part ${part} cannot write back to ${to}: ${d.message}`;
      if (was?.text !== text) {
        if (was) retract(was.d);
        /** @type {PageDiagnostic} */
        const listed = { code: "H011", severity: "warning", message: text, ...(d.fix ? { fix: d.fix } : {}), T: now(), part };
        said.set(key, { text, d: listed });
        report(listed);
      }
    } else if (was) { retract(was.d); said.delete(key); }
    return d ? { code: d.code, message: d.message } : null;
  };
  /**
   * The page's Controls: the wired page Controls in declaration order, then each part's part-local ones (a name that
   * is no Event input, with `to`). A Control with `to` carries its part, its target and why it cannot be written (or
   * null); a keyed one its instances for the record in force, each with its own `to`.
   * @returns {Array<Record<string, any>>}
   */
  function list() {
    /** @param {string} name  the page's name @param {Record<string, any>} c @param {{ part: string, ui: any } | null} own */
    const entry = (name, c, own) => {
      /** The name the part's UI declares it by. */
      const declared = typeof c.control === "string" ? c.control : name;
      const decl = own?.ui.controls?.[declared]?.decl ?? c.decl ?? {};
      const to = typeof decl.to === "string" ? decl.to : undefined;
      /** @type {Record<string, any>} */
      const item = { name, ...c, ...(own ? { part: own.part } : {}), ...(to && own ? { to, disabled: controlProblem(own.part, declared, to) } : {}) };
      const sharers = typeof c.part === "string" || c.local ? [] : sharersOf(name);
      if (sharers.length > 1) item.sharedBy = sharers;
      if (c.keyed && own) {
        const instances = /** @type {Array<Record<string, any>>} */ (compiledOf(own.part)?.instances?.[declared] ?? []);
        item.instances = instances.map(({ each: _, ...i }) => ({ ...i, ...(typeof i.to === "string" ? { disabled: controlProblem(own.part, `${name} [${i.key}]`, i.to) } : {}) }));
      }
      return item;
    };
    const out = Object.entries(controls).map(([name, c]) => entry(name, c, ownerOf(name, c)));
    for (const cp of composed.parts) {
      if (isPagePart(cp)) continue;
      const ui = uiOfPart(cp.name);
      for (const [name, c] of Object.entries(/** @type {Record<string, any>} */ (ui?.controls ?? {}))) {
        if (!c.local) continue;
        const { input: _, ...rest } = c;
        // a Control with `to` is its part's own, so its page name is `<part>.<control>` as a wired one's is
        out.push(entry(scopedName(cp.name, name), { ...rest, control: name }, { part: cp.name, ui }));
      }
    }
    return out;
  }
  /** A part-local Control's previews waiting for the next frame, the latest of each target. @type {Map<string, { part: string, to: string, value: unknown, what: string }>} */
  const waiting = new Map();
  /** Previews what the part-local Controls left waiting: the page calls it once a frame. */
  const flush = () => {
    const all = [...waiting.values()];
    waiting.clear();
    for (const w of all) preview(w.part, w.to, w.value, w.what);
  };
  /** Forgets the previews waiting, logging nothing: the run moved under them. */
  const drop = () => { waiting.clear(); };
  /**
   * How the page judges a record for one of its Controls before anything is logged or played: the refusal `control`
   * throws, or the Control with its target (a keyed one's instance's) and why that target cannot be written. `control`
   * and `judge` both begin here, so what one refuses the other does. In order: a phase that is not one; a Control the
   * page lacks; a key no instance of a keyed Control has; a part-local Control's record against its seam (N012, the
   * run's own check: such a record never reaches the run); a record outside the declared range the run cannot judge, a
   * part-local Control's and a keyed one's instance's (N012); a commit no build can check.
   * @param {string} name @param {Record<string, any>} record @param {unknown} phase
   * @returns {{ refusal: Error } | { c: Record<string, any>, to: string | undefined, disabled: { code: string, message: string } | null, what: string }}
   */
  function judged(name, record, phase) {
    if (phase !== "preview" && phase !== "commit") return { refusal: new TypeError(`a Control's phase is "preview" or "commit", not ${JSON.stringify(phase)}`) };
    const all = list();
    const c = all.find((x) => x.name === name);
    if (!c) return { refusal: new Error(`the page has no Control '${name}' (a page Control some wire takes, or a part-local one): its Controls are ${all.map((x) => x.name).join(", ") || "none"}`) };
    let to = c.to, disabled = c.disabled ?? null, what = name;
    /** The declaration whose range the run cannot judge: a part-local Control's (never a page input), a keyed one's instance's. @type {Record<string, any> | null} */
    let ranged = c.local ? c.decl ?? null : null;
    // a keyed Control whose UI the page cannot read has no instances to check: its input alone judges the record
    if (c.keyed && c.instances) {
      const inst = /** @type {Array<Record<string, any>>} */ (c.instances).find((i) => i.key === record?.key);
      if (!inst) return { refusal: new Error(`the Control '${name}' has no instance '${record?.key}': its keys are ${(c.instances ?? []).map((/** @type {any} */ i) => i.key).join(", ") || "none"}`) };
      to = inst.to; disabled = inst.disabled ?? null; what = `${name} [${inst.key}]`;
      ranged = { ...(c.decl ?? {}), ...inst };
    }
    // refused as the run refuses a page Control's record (N012; kit/run's control-input.js), before anything is logged:
    // a part-local Control's record never reaches the run, so its seam is judged here, by the run's own check
    // (defineUI always gives one that parses; a Control without a readable seam refuses every record)
    if (c.local) {
      const noSeam = typeof c.seam !== "string";
      const misfit = noSeam ? "its seam is missing, so the record cannot be judged" : controlSeamProblem(c.seam, record);
      if (misfit) return { refusal: new RunError([{ code: "N012", message: `a record for the Control ${what}: ${noSeam ? misfit : `the value does not fit the Control's seam, ${c.seam}: ${misfit}`}, so it is not logged and the run is unchanged` }]) };
    }
    const outside = ranged ? controlRangeProblem(ranged, record) : null;
    if (outside) return { refusal: new RunError([{ code: "N012", message: `a record for the Control ${what}: ${outside}, so it is not logged and the run is unchanged` }]) };
    // a commit (or a part-local change) that no build can check is a host mistake: refused before it is logged
    const missing = typeof to === "string" && !disabled && (c.local || phase === "commit") ? buildProblem?.(to) : null;
    if (missing) return { refusal: new Error(missing) };
    return { c, to, disabled, what };
  }
  /**
   * Why a Control's change that passed `judged` (and the log) still throws, or null: a part-local Control whose target
   * cannot be written (H011), or a record with no `value` to write back.
   * @param {{ c: Record<string, any>, to: string | undefined, disabled: { code: string, message: string } | null }} j @param {string} name @param {Record<string, any>} record
   * @returns {Error | null}
   */
  function writeRefusal(j, name, record) {
    if (typeof j.to !== "string") return null;
    if (j.disabled) return j.c.local ? new Error(`${j.disabled.code} ${j.disabled.message}`) : null;
    if (!record || !("value" in record)) return new TypeError(`the Control '${name}' writes its record's value back to ${j.to}, and ${JSON.stringify(record)} has none`);
    return null;
  }
  /**
   * What `control(name, record, o)` would throw, or null when it would take the record: the same checks in the same
   * order (`judged`, then the run's own check of a page Control's input as it is logged, kit/run's controlInputProblem,
   * then `writeRefusal`), with no effect on the run: nothing is logged, previewed or committed (it lists the Controls
   * as `list` does, which lists an H011 that holds). The render check asks it for every
   * record a view's markup can send (kit/page/host's viewJudge). What it cannot say: whether a value written back
   * builds (H012), which takes the build.
   * @param {string} name @param {Record<string, any>} record @param {{ phase?: "preview" | "commit" }} [o]
   * @returns {Error | null}
   */
  function judge(name, record, o = {}) {
    const j = judged(name, record, o.phase ?? "commit");
    if ("refusal" in j) return j.refusal;
    return (j.c.local ? null : controlInputProblem(name, /** @type {any} */ (j.c), record, now)) ?? writeRefusal(j, name, record);
  }
  /** The value a release writes to a target: a number rounded to the Control's step and held inside its range. @param {Record<string, any>} c @param {Record<string, unknown>} record */
  const released = (c, record) => (typeof record.value === "number" ? roundNumber(record.value, typeof c.decl?.step === "number" ? c.decl.step : undefined, { min: c.decl?.min, max: c.decl?.max }) : record.value);
  /**
   * What the release of a record `judge` accepts writes, with no effect: the target (a keyed one's instance's), the
   * value it gets, and why it cannot be written (H011, so a release writes nothing), or null for a Control with no `to`.
   * @param {string} name @param {Record<string, unknown>} record
   * @returns {{ part: string, to: string, value: unknown, disabled: { code: string, message: string } | null } | null}
   */
  function writes(name, record) {
    const j = judged(name, record, "commit");
    if ("refusal" in j || typeof j.to !== "string") return null;
    return { part: /** @type {string} */ (j.c.part), to: j.to, value: released(j.c, record), disabled: j.disabled };
  }
  /**
   * A Control's change from an on-screen form or a custom element (`record` is the Control's record, a keyed one's
   * with its `key`). A Control with an input logs it as a page input, stamped as a key is (`o.timeStamp`), and its
   * input carries the live value. With `to`, a `phase: "preview"` (a drag in flight) commits nothing, and a part-local
   * Control previews its target through the log, at most once a frame, as a Grip does; the release (`phase` "commit",
   * the default) gives the commit `{ part, to, value }` for the host to write back, a part-local one's preview logged
   * at once and a wired one's value checked before it is returned: a param's against its declared bounds and by the
   * run's own answer (run.refusal), an argument's by a build (a page with none throws, before the input is logged); a value
   * refused gives null and the page diagnostic H012. A target that cannot be written is H011: a part-local Control's change then throws, and one with an
   * input still plays and commits nothing. Throws for a Control the page lacks or an instance a keyed one lacks.
   * A record outside the Control's declared range (a number's min and max, a text's max in code points) is refused
   * with N012, a RunError: the run's own check for a page Control's record, and the same check here for the two the
   * run cannot judge, a part-local Control's and a keyed one's (its instance's range).
   * @param {string} name @param {Record<string, any>} record @param {{ phase?: "preview" | "commit", timeStamp?: number }} [o]
   * @returns {{ part: string, to: string, value: unknown } | null}
   */
  function control(name, record, o = {}) {
    const j = judged(name, record, o.phase ?? "commit");
    if ("refusal" in j) throw j.refusal;
    const { c, to, disabled, what } = j, phase = o.phase ?? "commit";
    if (!c.local) logInput({ kind: "control", part: PAGE, name, value: { ...record } }, o);
    const unwritten = writeRefusal(j, name, record);
    if (unwritten) throw unwritten;
    if (typeof to !== "string" || disabled) return null;
    const part = /** @type {string} */ (c.part), value = released(c, record);
    if (c.local) {
      const key = `${part} ${to}`;
      if (phase === "preview") { waiting.set(key, { part, to, value, what: `the Control ${what}` }); return null; }
      waiting.delete(key);
      if (!preview(part, to, value, `the Control ${what}`, PREVIEW.LOG)) return null;
    } else if (phase === "preview") return null;
    else if (!preview(part, to, value, `the Control ${what}`, PREVIEW.CHECK)) return null;
    return { part, to, value };
  }
  return { list, control, judge, writes, flush, drop };
}
