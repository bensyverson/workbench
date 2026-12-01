// The sound rules: a leg's `render` is called with the prescribed Programs' records and judged by the checker's own
// spectra and envelopes (dsp.js), never against the leg's code.

import { amplitudeAt, spectrumBins, spectrumPeaks, besselJ, lineOf } from "./dsp.js";
import { SOUND, ENVELOPE, BUDGET } from "./rules.js";

/** @typedef {{ note: number, velocity: number, start: number, duration: number }} Note */
/** @typedef {(record: any, notes: Note[], options: { frames: number }) => unknown} Render */
/** @typedef {{ record: any }} Ex */

const FRAMES = 2 * SOUND.rate;

/**
 * Calls render and checks the shape of what it gives.
 * @param {Render} render @param {any} record @param {Note[]} notes @param {number} frames
 * @returns {{ ok: true, samples: number[], ms: number } | { ok: false, why: string }}
 */
export function call(render, record, notes, frames) {
  const t0 = performance.now();
  /** @type {unknown} */
  let got;
  try { got = render(record, notes, { frames }); } catch (e) { return { ok: false, why: `render threw: ${e instanceof Error ? e.message : String(e)}` }; }
  const ms = performance.now() - t0;
  if (!Array.isArray(got)) return { ok: false, why: `render gave ${got === null ? "null" : typeof got === "object" ? (/** @type {any} */ (got)).constructor?.name ?? "an object" : typeof got}, not a plain array` };
  if (got.length !== frames) return { ok: false, why: `render gave ${got.length} samples for frames: ${frames}` };
  const bad = got.findIndex((x) => typeof x !== "number" || !Number.isFinite(x) || Math.abs(x) > 1 + 1e-9);
  if (bad >= 0) return { ok: false, why: `sample ${bad} is ${String(got[bad])}: every sample is a finite number in -1 to 1` };
  return { ok: true, samples: got, ms };
}

/** @param {number[]} x @param {number} from @param {number} to seconds */
const peak = (x, from, to) => { let m = 0; for (let i = Math.floor(from * SOUND.rate); i < Math.ceil(to * SOUND.rate) && i < x.length; i++) m = Math.max(m, Math.abs(x[i])); return m; };

/** The largest amplitude within 4 Hz of `hz` in a Hann spectrum of x[start .. start + n). @param {number[]} x @param {number} hz @param {number} start @param {number} n */
function peakNear(x, hz, start, n) {
  let m = 0;
  for (const b of spectrumBins(x, SOUND.rate, start, n)) if (Math.abs(b.hz - hz) <= 4) m = Math.max(m, b.amp);
  return m;
}

/** @param {number} n @param {number} d */
const round = (n, d = 4) => Number(n.toFixed(d));

/**
 * Lines a patch should show: a list of `{ hz, amp }` and the lines past which nothing is expected.
 * @param {number} centerHz @param {number} gain
 */
const sidebands = (centerHz, gain) => Array.from({ length: 7 }, (_, i) => i - 3).map((k) => ({ hz: lineOf(centerHz, SOUND.modulatorHz, k), amp: gain * Math.abs(besselJ(k, SOUND.index)) }));

/** The lines of the pair: a modulated by m, and c alone. */
export const pairLines = () => [...sidebands(SOUND.carrierHz, SOUND.master), { hz: SOUND.thirdHz, amp: SOUND.master * SOUND.thirdLevel }];
/** The lines of the rewired Program: a alone, and c modulated by m. */
export const rewiredLines = () => [{ hz: SOUND.carrierHz, amp: SOUND.master }, ...sidebands(SOUND.thirdHz, SOUND.master * SOUND.thirdLevel)];

/**
 * Whether x shows exactly these lines in its steady window.
 * @param {number[]} x @param {Array<{ hz: number, amp: number }>} lines @returns {string[]} what is wrong
 */
export function linesProblems(x, lines) {
  /** @type {string[]} */
  const out = [];
  for (const l of lines) {
    const got = amplitudeAt(x, SOUND.rate, l.hz, SOUND.windowStart, SOUND.windowLength);
    if (Math.abs(got - l.amp) > 0.01) out.push(`${l.hz} Hz: amplitude ${round(got)}, expected ${round(l.amp)} (within 0.01)`);
  }
  for (const p of spectrumPeaks(x, SOUND.rate, SOUND.windowStart, 32768, 0.004)) {
    if (!lines.some((l) => Math.abs(l.hz - p.hz) <= 40)) out.push(`a line at ${Math.round(p.hz)} Hz, amplitude ${round(p.amp)}, where none is expected`);
  }
  return out;
}

/** The one-operator envelope's probes: [label, measured peak, expected, tolerance]. @param {number[]} x */
function envelopeProbes(x) {
  const e = ENVELOPE;
  const attackAt = 0.0215;
  const releaseAt = 1;
  const decayed = (/** @type {number} */ after) => SOUND.master * e.sustain * Math.exp(-after / e.release);
  return [
    [`the attack's peak at ${attackAt} s`, peak(x, attackAt - 0.003, attackAt), SOUND.master * (1 - Math.exp(-attackAt / e.attack)), 0.035],
    ["the sustain's peak at 0.8 to 0.9 s", peak(x, 0.8, 0.9), SOUND.master * e.sustain, 0.02],
    [`the release's peak one time constant (${e.release} s) after the note ends`, peak(x, releaseAt + e.release - 0.0015, releaseAt + e.release + 0.0015), decayed(e.release), 0.015],
    ["the release's peak three time constants after", peak(x, releaseAt + 3 * e.release - 0.0015, releaseAt + 3 * e.release + 0.0015), decayed(3 * e.release), 0.008],
  ];
}

/** The steady spectrum of one operator with feedback 1, by the task's definition. */
function feedbackReference() {
  let y = 0;
  let ph = 0;
  const x = new Array(FRAMES);
  for (let i = 0; i < FRAMES; i++) { y = Math.sin(2 * Math.PI * ph + y); ph += SOUND.carrierHz / SOUND.rate; ph -= Math.floor(ph); x[i] = SOUND.master * y; }
  return x;
}

/**
 * Every sound rule. Each takes what it needs from `ctx`; a rule whose record is missing is skipped (the load rules
 * say why).
 * @param {{ render: Render, records: { oneOp: any, feedback: any, pair: any, rewired: any }, fail: (code: string, message: string) => void, measured: Record<string, unknown>, only: (stage: string) => boolean, budget?: typeof BUDGET }} ctx
 */
export function audioRules({ render, records, fail, measured, only, budget = BUDGET }) {
  const held = [SOUND.note];
  /** @param {string} code @param {string} what @param {ReturnType<typeof call>} r */
  const shaped = (code, what, r) => { if (!r.ok) fail(code, `${what}: ${r.why}`); return r.ok; };
  const pair = records.pair ? call(render, records.pair, held, FRAMES) : null;
  if (pair && !shaped("T704", "the pair", pair)) return;
  if (only("shape") && records.oneOp) {
    for (const n of [0, 1, 129, 300]) shaped("T704", `frames ${n}`, call(render, records.oneOp, held, n));
  }
  if (only("determinism") && pair?.ok) {
    const again = call(render, records.pair, held, FRAMES);
    if (!again.ok || JSON.stringify(again.samples) !== JSON.stringify(pair.samples)) fail("T705", "two renders of the same record and notes differ");
    for (const n of [300, 1000, 640]) {
      const short = call(render, records.pair, held, n);
      if (short.ok && JSON.stringify(short.samples) !== JSON.stringify(pair.samples.slice(0, n))) { fail("T705", `rendering ${n} frames is not the first ${n} of rendering ${FRAMES}: the sound depends on where the 128-frame blocks end`); break; }
    }
    if (records.oneOp) {
      call(render, records.oneOp, [{ note: 40, velocity: 0.5, start: 0.01, duration: 0.2 }], 5000);
      const third = call(render, records.pair, held, FRAMES);
      if (!third.ok || JSON.stringify(third.samples) !== JSON.stringify(pair.samples)) fail("T705", "a render after another render of a different patch differs: something is kept between calls");
    }
  }
  if (only("budget") && pair?.ok) {
    const before = process.memoryUsage().heapUsed;
    const timed = call(render, records.pair, held, FRAMES);
    const grew = (process.memoryUsage().heapUsed - before) / 1048576;
    measured.renderMs = timed.ok ? round(timed.ms, 1) : null;
    measured.heapGrowthMB = round(grew, 1);
    if (timed.ok && timed.ms > budget.renderMs) fail("T714", `rendering 2 s took ${Math.round(timed.ms)} ms; the budget is ${budget.renderMs} ms`);
    if (grew > budget.heapMB) fail("T714", `rendering 2 s grew the heap by ${Math.round(grew)} MB; the budget is ${budget.heapMB} MB`);
  }
  if (only("pair") && pair?.ok) {
    const bad = linesProblems(pair.samples, pairLines());
    if (bad.length) fail("T706", `the pair (a modulated by m, c alone): ${bad.slice(0, 4).join("; ")}${bad.length > 4 ? `; and ${bad.length - 4} more` : ""}`);
  }
  if (only("rewired") && records.rewired) {
    const re = call(render, records.rewired, held, FRAMES);
    if (shaped("T704", "the rewired Program", re) && re.ok) {
      const bad = linesProblems(re.samples, rewiredLines());
      if (bad.length) fail("T707", `the rewired Program (m moved from a to c): ${bad.slice(0, 4).join("; ")}${bad.length > 4 ? `; and ${bad.length - 4} more` : ""}`);
      else if (pair?.ok) {
        const diff = Math.max(...re.samples.map((v, i) => Math.abs(v - pair.samples[i])));
        if (diff < 0.01) fail("T707", "rewiring the modulator changed the sound by less than 0.01: the algorithm edit has no effect");
      }
    }
  }
  if (only("envelope") && records.oneOp) {
    const r = call(render, records.oneOp, [{ note: 69, velocity: 1, start: 0, duration: 1 }], FRAMES);
    if (shaped("T704", "the one-operator Program", r) && r.ok) {
      const bad = envelopeProbes(r.samples).filter(([, got, want, tol]) => Math.abs(/** @type {number} */ (got) - /** @type {number} */ (want)) > /** @type {number} */ (tol));
      if (bad.length) fail("T708", bad.map(([what, got, want, tol]) => `${what}: ${round(/** @type {number} */ (got))}, expected ${round(/** @type {number} */ (want))} (within ${tol})`).join("; "));
    }
  }
  if (only("feedback") && records.feedback) {
    const r = call(render, records.feedback, held, FRAMES);
    if (shaped("T704", "the feedback Program", r) && r.ok) {
      const ref = feedbackReference();
      const bad = [1, 2, 3, 4].map((k) => ({ k, got: amplitudeAt(r.samples, SOUND.rate, k * SOUND.carrierHz, SOUND.windowStart, SOUND.windowLength), want: amplitudeAt(ref, SOUND.rate, k * SOUND.carrierHz, SOUND.windowStart, SOUND.windowLength) })).filter((h) => Math.abs(h.got - h.want) > 0.01);
      if (bad.length) fail("T709", `feedback 1 on one operator: ${bad.map((h) => `harmonic ${h.k}: amplitude ${round(h.got)}, expected ${round(h.want)} (within 0.01)`).join("; ")}`);
    }
  }
  if (only("stealing") && records.oneOp) {
    const voices = Number(records.oneOp.params?.voices?.value);
    if (!(voices >= 2 && voices <= 8)) { fail("T710", `the one-operator Program's voices param is ${String(records.oneOp.params?.voices?.value)}: the task says 4`); return; }
    const midis = [48, 52, 55, 60, 64, 67, 71, 74, 76].slice(0, voices + 1);
    const notes = midis.map((n, i) => ({ note: n, velocity: 1, start: 0.1 * i, duration: 1.8 }));
    const r = call(render, records.oneOp, notes, FRAMES);
    if (shaped("T704", "the polyphony render", r) && r.ok) {
      const hz = (/** @type {number} */ n) => 440 * 2 ** ((n - 69) / 12);
      const stolen = peakNear(r.samples, hz(midis[0]), 44100, 16384);
      const kept = midis.slice(1).filter((n) => peakNear(/** @type {number[]} */ (r.samples), hz(n), 44100, 16384) < 0.1);
      if (stolen > 0.02 || kept.length) fail("T710", `${voices + 1} notes on ${voices} voices: the oldest (note ${midis[0]}) should be silent at 1 s and is at ${round(stolen)}${kept.length ? `; the newer notes ${kept.join(", ")} should sound and do not` : ""}`);
    }
  }
}
