// @ts-nocheck: a leg's files import the kit by bare name and are judged by the trial's checker, not by tsc.
// The engine: renders notes to a plain array of samples, in blocks of 128 frames. No imports, no clock, no random.
// The sine is written with + - * and Math.floor only, so it rounds the same in every engine; Math.exp and Math.pow
// are still the engine's own.

export const BLOCK = 128;
const TAU = 6.283185307179586;
const PI = 3.141592653589793;
const HALF_PI = 1.5707963267948966;
const MASTER = 0.5;
const SILENT = 1e-4;
const ATTACK_DONE = 0.999;

/** @param {number} x radians */
export function sin(x) {
  const k = Math.floor(x / TAU + 0.5);
  let r = x - k * TAU;
  if (r > HALF_PI) r = PI - r;
  else if (r < -HALF_PI) r = -PI - r;
  const r2 = r * r;
  return r * (1 + r2 * (-1 / 6 + r2 * (1 / 120 + r2 * (-1 / 5040 + r2 * (1 / 362880 + r2 * (-1 / 39916800 + r2 * (1 / 6227020800 + r2 * (-1 / 1307674368000))))))));
}

/** The one-pole step toward a target for a time constant in seconds. @param {number} seconds @param {number} rate */
const coefficient = (seconds, rate) => (seconds > 0 ? 1 - Math.exp(-1 / (seconds * rate)) : 1);

/** Operators in an order where every modulator comes before the operator it feeds. @param {any} record */
function plan(record) {
  const names = Object.keys(record.operator);
  const feeds = names.map((n) => record.modulate.filter((/** @type {any} */ e) => e.to === n).map((/** @type {any} */ e) => names.indexOf(e.from)));
  /** @type {number[]} */
  const order = [];
  const seen = new Set();
  const visit = (/** @type {number} */ i) => { if (seen.has(i)) return; seen.add(i); for (const j of feeds[i]) visit(j); order.push(i); };
  names.forEach((_, i) => visit(i));
  const ops = names.map((n) => {
    const o = record.operator[n];
    const e = record.envelope[o.env];
    return { ratio: o.ratio, level: o.level, feedback: o.feedback, sustain: e.sustain, kA: 0, kD: 0, kR: 0, e };
  });
  return { names, feeds, order, ops, outputs: record.output.map((/** @type {any} */ o) => names.indexOf(o.of)) };
}

/**
 * @param {any} record the built Program
 * @param {Array<{ note: number, velocity: number, start: number, duration: number }>} notes
 * @param {{ frames: number }} options
 * @returns {number[]}
 */
export function render(record, notes, { frames }) {
  const rate = record.params.sampleRate.value;
  const limit = record.params.voices.value;
  const { order, ops, feeds, outputs } = plan(record);
  for (const o of ops) { o.kA = coefficient(o.e.attack, rate); o.kD = coefficient(o.e.decay, rate); o.kR = coefficient(o.e.release, rate); }
  const events = [];
  for (const n of notes) {
    const on = Math.round(n.start * rate);
    events.push({ at: on, on: true, note: n, order: events.length }, { at: Math.max(on, Math.round((n.start + n.duration) * rate)), on: false, note: n, order: events.length + 1 });
  }
  events.sort((a, b) => a.at - b.at || (a.on === b.on ? a.order - b.order : a.on ? 1 : -1));
  /** @type {any[]} */
  let voices = [];
  let next = 0;
  const out = new Array(frames).fill(0);
  const level = new Array(ops.length).fill(0);
  for (let start = 0; start < frames; start += BLOCK) {
    const end = Math.min(frames, start + BLOCK);
    for (let t = start; t < end; t++) {
      while (next < events.length && events[next].at <= t) {
        const ev = events[next++];
        if (ev.on) {
          if (voices.length >= limit) voices.shift();
          const hz = 440 * Math.pow(2, (ev.note.note - 69) / 12);
          voices.push({ source: ev.note, gain: ev.note.velocity, ops: ops.map((o) => ({ phase: 0, step: (o.ratio * hz) / rate, e: 0, stage: 0, prev: 0 })) });
        } else {
          const v = voices.find((x) => x.source === ev.note);
          if (v) for (const s of v.ops) s.stage = 2;
        }
      }
      let mix = 0;
      for (const v of voices) {
        for (const i of order) {
          const s = v.ops[i];
          let m = ops[i].feedback * s.prev;
          for (const j of feeds[i]) m += level[j];
          const y = ops[i].level * s.e * sin(TAU * s.phase + m);
          level[i] = y;
          s.prev = y;
          s.phase += s.step;
          s.phase -= Math.floor(s.phase);
          if (s.stage === 0) { s.e += (1 - s.e) * ops[i].kA; if (s.e >= ATTACK_DONE) s.stage = 1; }
          else if (s.stage === 1) s.e += (ops[i].sustain - s.e) * ops[i].kD;
          else s.e += (0 - s.e) * ops[i].kR;
        }
        for (const i of outputs) mix += level[i] * v.gain;
      }
      voices = voices.filter((v) => !v.ops.every((s) => s.stage === 2 && s.e < SILENT));
      out[t] = Math.max(-1, Math.min(1, MASTER * mix));
    }
  }
  return out;
}

/** A short render of the Program's first phrase note, for a view to draw: 1,024 samples starting 0.1 s in. @param {any} record */
export function preview(record) {
  const rate = record.params.sampleRate.value;
  const notes = record.phrase.length ? record.phrase : [{ note: 69, velocity: 1, start: 0, duration: 1 }];
  const skip = Math.round(0.1 * rate);
  return render(record, [notes[0]], { frames: skip + 1024 }).slice(skip);
}

/** Notes the Program declares, with a tail so releases are heard. @param {any} record */
export function phraseOf(record) {
  const rate = record.params.sampleRate.value;
  const notes = record.phrase.length ? record.phrase : [{ note: 69, velocity: 1, start: 0, duration: 1 }];
  const end = notes.reduce((/** @type {number} */ m, /** @type {any} */ n) => Math.max(m, n.start + n.duration), 0) + 0.5;
  return { notes, frames: Math.ceil(end * rate) };
}
