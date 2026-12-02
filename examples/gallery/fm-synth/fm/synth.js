// The sound: operators, per-operator envelopes, cables, voices that steal the oldest.
// Everything here is a pure function of a patch and a list of notes; it makes samples, and
// samples are never state.
import { noteHz, opHz } from "./pitch.js";
import { orderedOps } from "./patch.js";
import { makeEnv, stepEnv, release as releaseEnv } from "./env.js";

const TWO_PI = 6.283185307179586;
const MAX_SECONDS = 20;

// The phrase as it sounds: transposed, and stretched in time, in seconds.
export function schedule(patch, notes) {
  const { transpose, stretch } = patch.settings;
  return notes.map((n) => ({
    note: Math.max(0, Math.min(127, n.note + transpose)), velocity: n.velocity,
    start: n.start * stretch, duration: n.duration * stretch,
  }));
}

// Seconds from 0 until the last note has ended and its release has died away.
export function lengthOf(patch, notes) {
  const end = notes.reduce((a, n) => Math.max(a, n.start + n.duration), 0);
  const tail = patch.ops.reduce((a, o) => Math.max(a, o.env.release), 0);
  return Math.min(MAX_SECONDS, end + 1.4 * tail + 0.05);
}

// Samples for `notes` (already scheduled) from time 0: { samples, peak, clipped }.
export function renderPatch(patch, notes, frames) {
  const { sampleRate: sr, voices: cap, gain, bits } = patch.settings;
  const ops = orderedOps(patch);
  const samples = new Float64Array(frames);
  if (ops === null) return { samples, peak: 0, clipped: 0 };
  const index = {};
  ops.forEach((o, i) => { index[o.name] = i; });
  // feeders[k]: the cables into operator k, as [source index, amount]
  const feeders = ops.map((o) => patch.mods.filter((m) => m.to === o.name && m.amount > 0).map((m) => [index[m.from], m.amount]));
  const timeline = notes
    .map((n, i) => {
      const start = Math.round(n.start * sr);
      return { n, i, start, end: Math.max(start, Math.round((n.start + n.duration) * sr)) };
    })
    .filter((t) => t.start < frames)
    .sort((x, y) => x.start - y.start || x.i - y.i);

  const voices = [];   // oldest first
  let next = 0;
  const outs = new Array(ops.length).fill(0);
  const scale = bits >= 24 ? 0 : Math.pow(2, bits - 1) - 1;   // 0: no bit crush
  let peak = 0, clipped = 0;

  for (let n = 0; n < frames; n++) {
    while (next < timeline.length && timeline[next].start === n) {
      const t = timeline[next];
      if (voices.length >= cap) voices.shift();   // steal the oldest, with no release
      const hz = noteHz(t.n.note);
      voices.push({
        end: t.end, released: false,
        envs: ops.map((o) => makeEnv(o.env, sr)),
        turns: ops.map(() => 0),
        step: ops.map((o) => opHz(o, hz) / sr),
        prev: ops.map(() => 0),
        amp: ops.map((o) => o.level * (1 - o.vel + o.vel * t.n.velocity)),
      });
      next += 1;
    }
    let mix = 0;
    for (const v of voices) {
      if (!v.released && n >= v.end) {
        v.released = true;
        for (const e of v.envs) releaseEnv(e);
      }
      for (let k = 0; k < ops.length; k++) {
        let mod = ops[k].feedback * v.prev[k];
        for (const [from, amount] of feeders[k]) mod += amount * outs[from];
        const y = stepEnv(v.envs[k]) * v.amp[k] * Math.sin(TWO_PI * v.turns[k] + mod);
        outs[k] = y;
        v.prev[k] = y;
        v.turns[k] += v.step[k];
        v.turns[k] -= Math.floor(v.turns[k]);
        if (ops[k].heard) mix += y;
      }
    }
    let out = gain * mix;
    const mag = Math.abs(out);
    if (mag > peak) peak = mag;
    if (mag > 1) { clipped += 1; out = out < 0 ? -1 : 1; }
    samples[n] = scale > 0 ? Math.round(out * scale) / scale : out;
    for (let i = voices.length - 1; i >= 0; i--) {
      const v = voices[i];
      if (v.released && v.envs.every((e) => e.level < 0.0005)) voices.splice(i, 1);
    }
  }
  return { samples, peak, clipped };
}
