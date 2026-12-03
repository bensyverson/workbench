// The page's Grips, as createPage lists and drags them (project/2026-11-27-controls-draft.md, requirements 7 and 8):
// each item's Grip at its point in its part's own frame (the view draws the handle and sends where the hand is, in
// that frame), a disabled one with its H011, and a drag that previews through the page's preview and releases a commit.
// The page's own seams (its parts' UIs, the compiled records, the run's state and params, the write problem, the
// preview) come in as functions, so this block holds no run of its own.

import { gripValue } from "./grips.js";
import { isPagePart } from "../workbench/page.js";
import { PREVIEW } from "./preview.js";

/** @typedef {import("./codes.js").PageDiagnostic} PageDiagnostic */
/**
 * What the Grips block takes from the page: the composed record; a part's UI and its compiled UI for the record in
 * force; the run's state and params of a part; the composed record in force (a rebuild changes it);
 * a target's site in the record in force; why a target cannot be written; a preview of a target; a cancelled drag's
 * way back (`restore`: the value and the record the drag began on, put in force through the log); the page's
 * diagnostics, and taking one back; and the run's T as text.
 * @typedef {{
 *   composed: any,
 *   uiOfPart: (part: string) => any,
 *   compiledOf: (part: string) => any,
 *   state: (part: string) => unknown,
 *   params: (part: string) => Record<string, any>,
 *   composedNow: () => any,
 *   siteOf: (part: string, to: string) => Record<string, any> | null,
 *   writeProblem: (part: string, to: string) => { code: string, message: string, fix?: string } | null,
 *   preview: (part: string, to: string, value: unknown, what: string, how?: import("./preview.js").PreviewMode) => boolean,
 *   restore?: (part: string, to: string, value: unknown, record: unknown) => void,
 *   report: (d: PageDiagnostic) => void,
 *   retract: (d: PageDiagnostic) => void,
 *   now: () => string,
 * }} GripSeams
 */

/** Whether two values of a Grip, each a number or a point, are one. @param {unknown} a @param {unknown} b */
const same = (a, b) => (Array.isArray(a) && Array.isArray(b) ? a.length === b.length && a.every((x, i) => x === b[i]) : a === b);

/** @param {unknown} e */
const messageOf = (e) => (e instanceof Error ? e.message : String(e));

/** @param {GripSeams} seams */
export function createGripDesk(seams) {
  const { composed, uiOfPart, compiledOf, state: stateOf, params: paramsOf, composedNow, siteOf, writeProblem, preview, restore = () => {}, report, retract, now } = seams;
  /**
   * The H011 listed for each Grip drawn disabled, by part, Grip and index, so one is one diagnostic while it lasts; a
   * Grip enabled again (or gone) takes its own back, so a disable that ended leaves nothing in the list.
   * @type {Map<string, { text: string, d: PageDiagnostic }>}
   */
  const said = new Map();
  /** Every Grip now, each `at` in its part's own frame. */
  function list() {
    /** @type {Array<{ part: string, grip: string, index: number, kind: string, label?: string, at: number[], to: string, disabled: { code: string, message: string } | null, item: unknown, axis?: number[], center?: number[], decl: any }>} */
    const out = [];
    /** The parts whose Grips this look read, and the Grips it found disabled. */
    const looked = new Set(), off = new Set();
    for (const cp of composed.parts) {
      if (isPagePart(cp)) continue;
      const ui = uiOfPart(cp.name);
      if (!ui || !Object.keys(ui.grips ?? {}).length) continue;
      const c = compiledOf(cp.name);
      const state = stateOf(cp.name);
      if (!c || state === null || state === undefined) continue;
      looked.add(cp.name);
      const params = paramsOf(cp.name);
      for (const [name, g] of Object.entries(/** @type {Record<string, any>} */ (ui.grips))) {
        const items = typeof g.each === "string" ? /** @type {unknown[]} */ (g.each.split(".").reduce((/** @type {any} */ o, /** @type {string} */ k) => o?.[k], state) ?? []) : [null];
        items.forEach((item, index) => {
          const args = typeof g.each === "string" ? [item, state, params] : [state, params];
          /** @param {string} key */
          const at = (key) => (g[key] === undefined ? undefined : /** @type {number[]} */ (c.value(`grips.${name}.${key}`, ...args)));
          let to, where, axis, center, disabled = null;
          // every lambda of the Grip inside the try: one that does not lower for this Program disables the Grip, and never throws out of the list
          try { to = /** @type {string} */ (c.value(`grips.${name}.to`, ...args)); where = /** @type {number[]} */ (at("at")); axis = at("axis"); center = at("center"); } catch (e) { disabled = { code: "H011", message: messageOf(e) }; }
          if (!disabled) disabled = writeProblem(cp.name, /** @type {string} */ (to));
          if (disabled) {
            const key = JSON.stringify([cp.name, name, index]);
            const text = `the Grip ${name} [${index}] of part ${cp.name} is drawn disabled: ${disabled.message}`;
            off.add(key);
            const was = said.get(key);
            if (was?.text !== text) {
              if (was) retract(was.d);
              /** @type {PageDiagnostic} */
              const d = { code: "H011", severity: "warning", message: text, ...(disabled.fix ? { fix: disabled.fix } : {}), T: now(), part: cp.name };
              said.set(key, { text, d });
              report(d);
            }
          }
          out.push({ part: cp.name, grip: name, index, kind: g.kind, ...(g.label ? { label: g.label } : {}), at: where ?? [NaN, NaN], to: /** @type {string} */ (to), disabled, item, axis, center, decl: g });
        });
      }
    }
    for (const [key, { d }] of said) if (looked.has(JSON.parse(key)[0]) && !off.has(key)) { retract(d); said.delete(key); }
    return out;
  }
  /** The drags in flight, each with its latest unflushed value. @type {Set<{ flush: () => void, drop: () => void, cancel: () => void }>} */
  const drags = new Set();
  /** Previews what the drags in flight left waiting: the page calls it once a frame. */
  const flush = () => { for (const d of [...drags]) d.flush(); };
  /** Drops every drag in flight, logging nothing: a host calls it when the run moved under them (a new text). */
  const drop = () => { for (const d of [...drags]) d.drop(); };
  /** Cancels every drag in flight, a preview of it taken back through the log: a host calls it before it moves the run. */
  const cancel = () => { for (const d of [...drags]) d.cancel(); };
  /** The record in force for a part, by identity. @param {string} part */
  const recordNow = (part) => composedNow()?.parts?.find((/** @type {any} */ p) => p.name === part)?.record;
  /**
   * Takes hold of a Grip at a point of its part's frame. Its moves preview through the log, at most one input a frame
   * (a param input, or a rebuild built with the argument overridden), and its release gives the commit, `{ to, value }`,
   * for the host to write back. A drag that never moved the value off where it began (a Grip held and let go in place)
   * logs nothing and releases null. A disabled Grip cannot be taken (its H011).
   *
   * A drag ends three ways. `release()` commits. `cancel()` drops it and its preview: when a preview of it was logged,
   * the value and the record it began on are put in force again through the log (`restore`), so a replay reaches the
   * same state, and nothing is written back. And the desk drops it, logging nothing, when the part's record in force
   * is no longer the one this drag left there (a new text, another edit's rebuild, a rewind) or the host says so
   * (`drop`): its address, its range and its starting value were the old record's. A dropped drag is not `live`: its
   * moves do nothing and its release gives null.
   * @param {{ part: string, grip: string, index: number }} ref @param {number[]} point
   */
  function grab(ref, point) {
    const g = list().find((x) => x.part === ref.part && x.grip === ref.grip && x.index === ref.index);
    if (!g) throw new Error(`no Grip ${ref.grip} [${ref.index}] on part ${ref.part}`);
    if (g.disabled) throw new Error(`${g.disabled.code} ${g.disabled.message}`);
    const site = siteOf(g.part, g.to);
    const param = g.to.startsWith("param.") ? g.to.slice(6) : null;
    const v0 = param !== null ? paramsOf(g.part)[param] ?? site?.value : site?.value;
    const p0 = point;
    /** The record the drag began on, and the one in force as this drag last left it. */
    const record0 = recordNow(g.part);
    let mine = record0;
    /** Whether a preview of this drag is in the log. */
    let shown = false;
    /** Whether the hand has moved the value off where the drag began, whether or not it built. */
    let moved = false;
    let live = true;
    /** @type {unknown} */
    let pending;
    /** @type {unknown} */
    let last = v0;
    const drag = {
      drop() { live = false; pending = undefined; drags.delete(drag); },
      cancel() {
        if (!drag.holds()) return;
        drag.drop();
        if (shown) restore(g.part, g.to, v0, record0);
      },
      /** Whether the drag still holds: the record in force is the one it left there. */
      holds() { if (live && recordNow(g.part) !== mine) drag.drop(); return live; },
      flush() {
        if (!drag.holds() || pending === undefined) return;
        const value = pending;
        pending = undefined;
        // a hand that has not moved the value off where the drag began has put in nothing
        if (!shown && same(value, v0)) return;
        moved = true;
        if (preview(g.part, g.to, value, `the Grip ${g.grip} [${g.index}]`, PREVIEW.LOG)) { last = value; shown = true; }
        mine = recordNow(g.part);
      },
    };
    drags.add(drag);
    return {
      /** False once the drag was released, cancelled or dropped. */
      get live() { return drag.holds(); },
      /** @param {number[]} p @param {{ alt?: boolean }} [o] */
      move(p, o = {}) {
        if (!live) return;
        pending = gripValue({ kind: /** @type {any} */ (g.kind), v0: /** @type {any} */ (v0), p0, p, axis: g.axis, center: g.center, unit: g.decl.unit, step: g.decl.step, min: site?.min, max: site?.max, whole: site?.whole, alt: o.alt });
      },
      // the last move is in force at once, as every preview is, so the write-back's rebuild, also at once, comes after it
      /** @returns {{ to: string, value: unknown } | null} */
      release() {
        if (!drag.holds()) return null;
        drag.flush();
        drag.drop();
        return moved ? { to: g.to, value: last } : null;
      },
      /** Drops the drag and its preview; nothing is committed. */
      cancel: () => drag.cancel(),
    };
  }
  return { list, grab, flush, drop, cancel };
}
