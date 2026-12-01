// A `control` input to the page, checked before it is logged (kit/run's README, "The page part"): the composed page
// declares the Control (N013), the record fits its seam (N012), and it is inside what the Control declares beyond the
// seam, which a seam cannot say: a number's min and max, a text's length in code points (N012; the view contract
// draft's seam rule 3). Every sender's record passes here, since the log is the only way in: an on-screen form, a
// view's wb-control, a key, a device adapter, run.input, and a log handed to createRun. A record outside
// is refused, never clamped: it is the sender's claim, and a log holds only what was sent.

import { parseSeam, valueProblem } from "../seam/index.js";
import { RunError } from "./codes.js";

/** @import { Entry } from "./log.js" */

/** The most code points a text Control's value holds when its declaration gives no `max` (kit/define's Control kinds). */
export const TEXT_MAX = 256;

/**
 * Why a record is outside what its Control declares beyond the seam, or null: a number's `value` below `min` or above
 * `max`, a text's `value` longer than `max` code points. The record is taken as one that fits the seam. Every other
 * kind's seam says all there is to check here.
 * @param {Record<string, any>} decl  the Control's declaration (a keyed one's instance, merged over it)
 * @param {Record<string, any>} record
 * @returns {string | null}
 */
export function controlRangeProblem(decl, record) {
  const v = record?.value;
  if (decl?.kind === "number" && typeof v === "number") {
    const sendRange = `send a value from ${decl.min} to ${decl.max}`;
    if (typeof decl.min === "number" && !(v >= decl.min)) return `its value ${v} is below the minimum ${decl.min} the Control declares (min ${decl.min}, max ${decl.max}): lower the Control's min to at most ${v}, or ${sendRange}`;
    if (typeof decl.max === "number" && !(v <= decl.max)) return `its value ${v} is above the maximum ${decl.max} the Control declares (min ${decl.min}, max ${decl.max}): raise the Control's max to at least ${v}, or ${sendRange}`;
  }
  if (decl?.kind === "text" && typeof v === "string") {
    const max = typeof decl.max === "number" ? decl.max : TEXT_MAX;
    // the cheap bound first: a string has at most as many code points as UTF-16 units
    if (v.length > max) {
      let n = 0;
      for (const _ of v) n++;
      if (n > max) {
        const change = typeof decl.max === "number" ? `raise the Control's max to at least ${n}` : `declare max: ${n} or more on the Control (it holds ${TEXT_MAX} when it declares none)`;
        return `its value has ${n} characters (code points), more than the maximum of ${max} the Control ${typeof decl.max === "number" ? "declares" : "holds when it declares none"}: ${change}, or send at most ${max} characters`;
      }
    }
  }
  return null;
}

/**
 * Why a record does not fit a Control's seam (`Event<{ … }>`, as kit/define makes it), or null: an unknown field, a
 * missing one, a wrong type, a record that is not one. The one check for a wired Control's record (checkedControl)
 * and a part-local Control's (kit/page), which no run judges. A seam that does not parse is a problem too: a record
 * is never passed unjudged.
 * @param {string} seam  the Control's printed seam
 * @param {unknown} record
 * @returns {string | null}
 */
export function controlSeamProblem(seam, record) {
  const parsed = /** @type {any} */ (parseSeam(seam));
  return parsed.ok ? valueProblem(parsed.type.of, record) : `the seam is unreadable (${parsed.error}), so the record cannot be judged`;
}

/**
 * Checks a `control` input to the page before it is logged. Returns the entry with its own copy of the value (a host
 * that reuses or changes its object changes nothing). Throws a RunError, the run unchanged. A keyed Control's range is
 * each instance's, from its part's record, which the composed page does not hold: here its record is judged by the
 * seam, and kit/page checks the instance's range before it logs one.
 * @param {Entry} e
 * @param {Record<string, { seam: string, keyed?: boolean, decl?: Record<string, any> }>} controls  the composed page's
 * @param {Map<string, any>} seams  each Control's parsed seam type
 * @param {(t: any) => string} at
 * @returns {Entry}
 */
export function checkedControl(e, controls, seams, at) {
  const name = /** @type {string} */ (e.name);
  const refuse = (/** @type {string} */ code, /** @type {string} */ what) => new RunError([{ code, message: `a control input at ${at(e.T)} ${what}, so it is not logged and the run is unchanged` }]);
  if (!Object.hasOwn(controls, name)) throw refuse("N013", `names the Control '${name}', which the composed page lacks (its Controls: ${Object.keys(controls).join(", ") || "none"})`);
  const value = structuredClone(e.value);
  const bad = valueProblem(seams.get(name).of, value);
  if (bad) throw refuse("N012", `to page.out.${name}: the value does not fit the Control's seam, ${controls[name].seam}: ${bad}`);
  const outside = controls[name].keyed ? null : controlRangeProblem(controls[name].decl ?? {}, /** @type {Record<string, any>} */ (value));
  if (outside) throw refuse("N012", `to page.out.${name}: ${outside}`);
  return { ...e, value };
}

/**
 * Why the run would refuse a `control` input to one page Control when it is logged, or null: `checkedControl` on that
 * Control alone, with no run and no log. A judge asks it before sending (kit/page's `controlProblem`), so its answer
 * is the run's own. A Control whose seam cannot be read refuses every record: none is passed unjudged.
 * @param {string} name @param {{ seam: string, keyed?: boolean, decl?: Record<string, any> }} control  the composed page's
 * @param {unknown} value  the record @param {() => string} at  the instant, as a message says it
 * @returns {RunError | null}
 */
export function controlInputProblem(name, control, value, at) {
  const parsed = /** @type {any} */ (typeof control?.seam === "string" ? parseSeam(control.seam) : { ok: false, error: "it has none" });
  if (!parsed.ok) return new RunError([{ code: "N012", message: `a control input at ${at()} to page.out.${name}: the Control's seam is unreadable (${parsed.error}), so the record cannot be judged` }]);
  try { checkedControl(/** @type {any} */ ({ kind: "control", name, value }), { [name]: control }, new Map([[name, parsed.type]]), at); } catch (e) {
    if (e instanceof RunError) return e;
    throw e;
  }
  return null;
}
