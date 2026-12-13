// The comparison: for each sample point, the control the browser's `elementFromPoint` reaches against the control `wb run`'s
// press reaches. A point is compared only where the core's answer holds `MARGIN` px around it (so an edge, where one pixel of
// drift is a different answer, is not a finding). A difference is then one of: the core's documented aim (a press within 12 px of
// a control's landed point reaches it though the point is off its shape), a refused element (the core does not aim at it and says
// so), a known record (known.js), or a real disagreement.

import { axes, MARGIN } from "./points.js";
import { keyOf } from "./headless.js";
import { NONE } from "./scene.js";

/** The reach of the core's aim in a press, in CSS pixels (bench/VIEWS.md ... `at=`: "else the nearest landed within 12 px"; crates/wb-core README, Gestures). */
export const AIM_PX = 12;

/**
 * @typedef {import("./headless.js").Point} Point
 * @typedef {{ point: Point, core: string, browser: string }} Row one point and the two answers
 * @typedef {{
 *   samples: number,
 *   unstable: number,
 *   compared: number,
 *   agree: number,
 *   aim: Row[],
 *   refused: Row[],
 *   known: Map<string, Row[]>,
 *   real: Row[],
 * }} Result
 */

/**
 * The record key of a pair of answers: what each is, by the description the scene gave its control (`none` as it is).
 * @param {string} core
 * @param {string} browser
 * @param {(answer: string) => string} what
 * @returns {string}
 */
export const recordKey = (core, browser, what) => `${what(core)} -> ${what(browser)}`;

/**
 * @param {{
 *   samples: readonly Point[],
 *   core: ReadonlyMap<string, string>,
 *   browser: Readonly<Record<string, string>>,
 *   landed: readonly { id: string, at: Point }[],
 *   refused: ReadonlySet<string>,
 *   known: ReadonlySet<string>,
 *   what: (answer: string) => string,
 * }} input `core` and `browser` answer by `keyOf(point)`; `refused` is the controls the fixture says the core cannot aim at;
 *   `known` the record keys that are not failures; `what` names an answer for a record
 * @returns {Result}
 */
export function compare({ samples, core, browser, landed, refused, known, what }) {
  /** @type {Result} */
  const out = { samples: samples.length, unstable: 0, compared: 0, agree: 0, aim: [], refused: [], known: new Map(), real: [] };
  const at = new Map(landed.map((l) => [l.id, l.at]));
  for (const point of samples) {
    const here = core.get(keyOf(point));
    const theirs = browser[keyOf(point)];
    if (here === undefined || theirs === undefined) throw new Error(`no answer at ${keyOf(point)} (core ${here}, browser ${theirs})`);
    if (axes(point, MARGIN).some((q) => core.get(keyOf(q)) !== here)) {
      out.unstable += 1;
      continue;
    }
    const row = { point, core: here, browser: theirs };
    if (refused.has(theirs)) {
      out.refused.push(row);
      continue;
    }
    out.compared += 1;
    if (here === theirs) {
      out.agree += 1;
      continue;
    }
    const landedAt = at.get(here);
    if (theirs === NONE && landedAt && Math.hypot(landedAt.x - point.x, landedAt.y - point.y) <= AIM_PX) {
      out.aim.push(row);
      continue;
    }
    const key = recordKey(here, theirs, what);
    if (known.has(key)) {
      const rows = out.known.get(key) ?? [];
      rows.push(row);
      out.known.set(key, rows);
      continue;
    }
    out.real.push(row);
  }
  return out;
}

/**
 * A row as a person reads it.
 * @param {Row} r
 * @param {(answer: string) => string} what
 * @returns {string}
 */
export function describeRow(r, what) {
  const named = (/** @type {string} */ a) => (what(a) === a ? a : `${a} [${what(a)}]`);
  return `(${r.point.x},${r.point.y}): core presses ${named(r.core)}, browser reaches ${named(r.browser)}`;
}

/**
 * What fails a fixture in one browser: each real disagreement, and each record of `known` that no point showed (the
 * disagreement is gone, so the record is stale).
 * @param {Result} result
 * @param {ReadonlyMap<string, string>} known the fixture's records, by `recordKey`
 * @param {(answer: string) => string} what
 * @param {{ strict?: boolean, named?: number }} [options] `strict` counts a recorded disagreement as real; `named` is how many rows a message lists
 * @returns {string[]} the problems, none when the fixture passes
 */
export function verdict(result, known, what, { strict = false, named = 12 } = {}) {
  /** @type {string[]} */
  const problems = [];
  const real = strict ? [...result.real, ...[...result.known.values()].flat()] : result.real;
  if (real.length > 0) {
    problems.push(
      `${real.length} of ${result.compared} compared points reach another control in the browser than the core presses:\n` +
        real.slice(0, named).map((r) => `  ${describeRow(r, what)}`).join("\n") +
        (real.length > named ? `\n  ... and ${real.length - named} more` : ""),
    );
  }
  if (!strict) {
    for (const [key, why] of known) {
      if (!result.known.has(key)) problems.push(`known record "${key}" matched no point: the disagreement is gone, delete the record from known.js (it said: ${why})`);
    }
  }
  return problems;
}
