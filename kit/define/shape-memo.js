// The matcher's memo of named values (shapes.js): the kit's depth ceilings, what one match asked of them, and where a
// remembered match may be used again.

import { TAG, tagged } from "./tags.js";

/** @import * as T from "./define.js" */
/** @import { Found, Env } from "./shapes.js" */

/** How deep one named shape nests at most, whatever its own `depth` says: a JavaScript value can hold itself. */
export const DEPTH_CEILING = 64;

/**
 * How deep a value nests at most, counted in the shapes on the way down to it from its argument's spec: every shape
 * name, object, list, record, oneOf and data() is one, and the ceiling is asked of each. The per-name ceiling alone
 * lets shapes that hold each other in a ring nest to 64 times their number, and the matcher goes down one call per
 * shape, so this count is what bounds its stack, whatever a Grammar spends per level. V8's default stack overflows
 * from 1,090 shapes down with cold code (kit/define/README.md, "Depth", has the measurement), so this is half of that.
 */
export const NESTING_CEILING = 512;

/**
 * What matching one named value asked of the names it is inside, gathered while it is matched, so that the match can
 * stand where they answer the same. Counts are as the match it was made under counts them.
 * @typedef {object} Asked
 * @property {Map<string, number>} most  per name, the deepest a value of it inside was found, and passed
 * @property {number} steps  the most shapes down that a value inside was found at, and passed
 * @property {Set<string>} refused  the names a value inside was refused as too deep under
 * @property {boolean} refusedSteps  whether a value inside was refused as past the nesting ceiling
 */

/**
 * A named value matched (`v`): what was found and made of it, and what its match asked (`Asked`, made relative:
 * `most` and `steps` count from the match's own, `exact` and `step` are the counts that a refusal inside spelled out).
 * @typedef {{ v: unknown, o: Found, value: unknown, most: Map<string, number>, steps: number, exact: Map<string, number>, step: number | undefined }} Matched
 */

/** How deep a named shape nests at most: its `depth`, under the kit's ceiling. @param {unknown} entry @returns {{ limit: number, declared: unknown }} */
export function limitOf(entry) {
  const declared = /** @type {{ depth?: unknown } | undefined} */ (tagged(entry)?.[TAG] === "data" ? /** @type {T.DataTag} */ (entry).opts : undefined)?.depth;
  return { limit: typeof declared === "number" ? Math.min(declared, DEPTH_CEILING) : DEPTH_CEILING, declared };
}

/**
 * Notes, for the named value being matched, that something `steps` shapes down inside it asked the nesting ceiling.
 * @param {Asked} asked @param {number} steps
 */
export function askSteps(asked, steps) {
  if (steps > NESTING_CEILING) asked.refusedSteps = true;
  else asked.steps = Math.max(asked.steps, steps);
}

/**
 * The invariant of a reused match: a match of name N on value v at place p may be reused wherever every depth it passed
 * still passes and every depth refusal inside it sees the same count (per name, and in shapes down), because in a
 * finite tree no value inside v is a value v is inside. N, p and v are the memo's key; the counts are asked here.
 * @param {Matched} m @param {Env} env @param {number} steps
 */
export function stands(m, env, steps) {
  if (steps + m.steps > NESTING_CEILING) return false;
  if (m.step !== undefined && m.step !== steps) return false;
  for (const [name, more] of m.most) if ((env.counts.get(name) ?? 0) + more > limitOf(env.shapes[name]).limit) return false;
  for (const [name, count] of m.exact) if ((env.counts.get(name) ?? 0) !== count) return false;
  return true;
}

/**
 * Hands what a matched value asked on to the named value it was matched inside, counted from here.
 * @param {Matched} m @param {Env} env @param {number} steps
 */
export function carry(m, env, steps) {
  const asked = env.asked;
  if (!asked) return;
  for (const [name, more] of m.most) asked.most.set(name, Math.max(asked.most.get(name) ?? 0, (env.counts.get(name) ?? 0) + more));
  asked.steps = Math.max(asked.steps, steps + m.steps);
  for (const name of m.exact.keys()) asked.refused.add(name);
  if (m.step !== undefined) asked.refusedSteps = true;
}
