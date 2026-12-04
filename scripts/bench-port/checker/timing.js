// A passing entry's emitted JavaScript timed against the original function on the same inputs. Information only:
// nothing here passes or fails an entry. A time is per call: after a warm-up, the median of several samples, the two
// sides taking turns so a slow spell of the machine falls on both.
import { usage } from "../../../kit/emit/js/index.js";
import { random } from "./random.js";
import { seed } from "./seed.js";

/** @import { EntrySpec } from "./spec.js" */

/** @typedef {{ repeats?: number, warmMs?: number, sampleMs?: number }} Effort */
/** @typedef {Effort & { args?: (...a: any[]) => any[], tell?: (e: unknown) => string }} TimeOptions  `args`: a proposal's adapter, applied outside the timed calls; `tell`: how a thrown error is worded */

export const EFFORT = Object.freeze({ repeats: 7, warmMs: 60, sampleMs: 10 });
/** How many of an entry's inputs are timed when it declares no timing inputs. */
const INPUTS = 32;
/** The most calls one sample makes when each needs arguments of its own, made before the clock starts. */
const FRESH_CALLS = 50000;

/**
 * @typedef {object} Timing
 * @property {string | null} label  what the declared timing inputs are
 * @property {number} inputs
 * @property {number} repeats
 * @property {number | null} original  milliseconds a call; null when there is no original to time against
 * @property {number | null} emitted
 * @property {number | null} ratio  emitted over original
 * @property {number} spread  the wider of the two sides' middle half of samples, as a share of its median
 * @property {string | null} failed  why no time was taken
 */

/** @param {number[]} xs */
export function median(xs) {
  const s = [...xs].sort((a, b) => a - b);
  const mid = Math.floor(s.length / 2);
  return s.length % 2 ? s[mid] : (s[mid - 1] + s[mid]) / 2;
}

/** Keeps a timed call's result alive, so the engine cannot drop the call. @type {unknown[]} */
const kept = [undefined];

/**
 * @param {(...a: any[]) => unknown} f @param {any[][]} tuples @param {boolean} fresh
 * @returns {(passes: number) => number}  the milliseconds `passes` runs over the tuples take
 */
function sampler(f, tuples, fresh) {
  return (passes) => {
    const own = fresh ? Array.from({ length: passes }, () => structuredClone(tuples)) : null;
    const before = performance.now();
    for (let p = 0; p < passes; p++) {
      const batch = own ? own[p] : tuples;
      for (let i = 0; i < batch.length; i++) kept[0] = f(...batch[i]);
    }
    return performance.now() - before;
  };
}

/**
 * Warms a side up and finds how many passes make one sample long enough to read the clock by.
 * @param {(passes: number) => number} sample @param {number} most @param {Required<Effort>} o
 */
function calibrate(sample, most, o) {
  let passes = 1;
  let spent = 0;
  for (let runs = 1; ; runs++) {
    const ms = sample(passes);
    spent += ms;
    if (ms < o.sampleMs && passes < most) passes = Math.min(most, passes * 2);
    else if (runs >= 3 && spent >= o.warmMs) return passes;
    if (runs >= 40) return passes;
  }
}

/**
 * @param {string} name @param {EntrySpec} entry @param {(...a: any[]) => unknown} emitted @param {TimeOptions} [o]
 * @returns {Timing}
 */
export function timeEntry(name, entry, emitted, o = {}) {
  const effort = { repeats: o.repeats ?? EFFORT.repeats, warmMs: o.warmMs ?? EFFORT.warmMs, sampleMs: o.sampleMs ?? EFFORT.sampleMs };
  const declared = entry.timing;
  /** @type {Timing} */
  const out = { label: declared?.label ?? null, inputs: 0, repeats: effort.repeats, original: null, emitted: null, ratio: null, spread: 0, failed: null };
  try {
    const r = random(seed(name));
    const tuples = declared?.cases ? declared.cases() : Array.from({ length: Math.min(entry.n, INPUTS) }, (_, i) => entry.cases(r, i));
    out.inputs = tuples.length;
    const original = declared && declared.original !== undefined ? declared.original : entry.oracle;
    const fresh = declared?.fresh === true;
    const most = fresh ? Math.max(1, Math.floor(FRESH_CALLS / tuples.length)) : 1 << 20;
    const sides = [
      ...(original ? [{ side: /** @type {const} */ ("original"), sample: sampler(original, structuredClone(tuples), fresh) }] : []),
      { side: /** @type {const} */ ("emitted"), sample: sampler(emitted, structuredClone(tuples).map((t) => (o.args ? o.args(...t) : t)), fresh) },
    ].map((s) => ({ ...s, passes: calibrate(s.sample, most, effort), times: /** @type {number[]} */ ([]) }));
    for (let i = 0; i < effort.repeats; i++) for (const s of sides) s.times.push(s.sample(s.passes) / (s.passes * tuples.length));
    for (const s of sides) {
      const m = median(s.times);
      out[s.side] = m;
      const sorted = [...s.times].sort((a, b) => a - b);
      const quarter = Math.floor(sorted.length / 4);
      if (m > 0) out.spread = Math.max(out.spread, (sorted[sorted.length - 1 - quarter] - sorted[quarter]) / m);
    }
    if (out.original && out.emitted !== null) out.ratio = out.emitted / out.original;
  } catch (e) {
    out.failed = o.tell ? o.tell(e) : /** @type {Error} */ (e).message;
  }
  return out;
}

/**
 * @typedef {object} Limit
 * @property {string} label
 * @property {number | null} original  milliseconds, run once
 * @property {number | null} emitted
 * @property {{ steps: number, cells: number } | null} used  what the CPU tier's budgets counted
 * @property {string | null} failed  why the emitted JavaScript gave no answer
 */

/**
 * An input of the size the original is really run on, run once on each side: whether the rewrite's budgets allow it.
 * @param {EntrySpec} entry @param {(...a: any[]) => unknown} emitted
 * @param {TimeOptions & { metered?: boolean }} [o]  `metered`: the emitted code counts budgets (the CPU tier)
 * @returns {Limit | null}
 */
export function probeLimit(entry, emitted, o = {}) {
  if (!entry.limit) return null;
  /** @type {Limit} */
  const out = { label: entry.limit.label, original: null, emitted: null, used: null, failed: null };
  const once = (/** @type {() => unknown} */ f) => { const before = performance.now(); kept[0] = f(); return performance.now() - before; };
  try {
    const args = entry.limit.args();
    const original = entry.timing && entry.timing.original !== undefined ? entry.timing.original : entry.oracle;
    if (original) { const own = structuredClone(args); out.original = once(() => original(...own)); }
    const own = o.args ? o.args(...structuredClone(args)) : structuredClone(args);
    try { out.emitted = once(() => emitted(...own)); } finally { if (o.metered) out.used = usage(); }
  } catch (e) {
    out.failed = o.tell ? o.tell(e) : /** @type {Error} */ (e).message;
  }
  kept[0] = undefined;
  return out;
}
