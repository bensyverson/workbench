// The sound (original/synth.js): operators, per-operator envelopes, cables, voices that steal the oldest.
import { noteHz, opHz } from "./pitch.js";
import { makeEnv, stepEnv, release } from "./env.js";
import { orderedOpsList, cyclicPatch } from "./patch.js";

const TWO_PI = 6.283185307179586;
const MAX_SECONDS = 20;

// Fallbacks for an index read (a read of a list is possibly empty; these are never reached in range).
const NO_SPEC = { attack: 0, decay: 0, sustain: 0, release: 0 };
const NO_ENV = { level: 0, stage: "release", spec: NO_SPEC, a: 0, d: 0, r: 0 };
const NO_TONE = { note: 0, velocity: 0, i: 0, start: 0, end: 0 };
const NO_OP = { name: "", ratio: 0, level: 0, feedback: 0, detune: 0, fixed: 0, vel: 0, heard: false, env: NO_SPEC };

// The phrase as it sounds: transposed, and stretched in time, in seconds.
export function schedule(patch, notes) {
  const transpose = patch.settings.transpose;
  const stretch = patch.settings.stretch;
  const out = [];
  for (const n of notes) {
    out.push({
      note: Math.max(0, Math.min(127, n.note + transpose)), velocity: n.velocity,
      start: n.start * stretch, duration: n.duration * stretch,
    });
  }
  return out;
}

// Seconds from 0 until the last note has ended and its release has died away.
export function lengthOf(patch, notes) {
  let end = 0;
  for (const n of notes) end = Math.max(end, n.start + n.duration);
  let tail = 0;
  for (const o of patch.ops) tail = Math.max(tail, o.env.release);
  return Math.min(MAX_SECONDS, end + 1.4 * tail + 0.05);
}

// The index of the operator named `name` in `ops`, or -1.
function opIndex(ops, name) {
  for (let i = 0; i < ops.length; i++) {
    if (ops[i].name === name) return i;
  }
  return -1;
}

// A timeline item sorts before another by start, then by its place in the phrase.
function before(x, y) {
  return x.start < y.start || (x.start === y.start && x.i < y.i);
}

// The list without its first item (the oldest voice), in the same order.
function withoutFirst(xs) {
  const out = [];
  let first = true;
  for (const x of xs) {
    if (!first) out.push(x);
    first = false;
  }
  return out;
}

// A voice whose every envelope has died away after its release.
function quiet(v) {
  if (!v.released) return false;
  for (const e of v.envs) {
    if (!(e.level < 0.0005)) return false;
  }
  return true;
}

// Samples for `notes` (already scheduled) from time 0: { samples, peak, clipped }.
export function renderPatch(patch, notes, frames) {
  const sr = patch.settings.sampleRate;
  const cap = patch.settings.voices;
  const gain = patch.settings.gain;
  const bits = patch.settings.bits;
  const samples = [];
  for (let n = 0; n < frames; n++) samples.push(0);
  if (cyclicPatch(patch)) return { samples: samples, peak: 0, clipped: 0 };
  const ops = orderedOpsList(patch);

  // every cable with an amount above 0, in the patch's order: into operator `into` from `from`
  const cables = [];
  for (const m of patch.mods) {
    if (m.amount > 0) cables.push({ into: opIndex(ops, m.to), from: opIndex(ops, m.from), amount: m.amount });
  }

  const timeline = [];
  for (let i = 0; i < notes.length; i++) {
    const n = notes[i];
    const start = Math.round(n.start * sr);
    const end = Math.max(start, Math.round((n.start + n.duration) * sr));
    if (start < frames) timeline.push({ note: n.note, velocity: n.velocity, i: i, start: start, end: end });
  }
  // insertion sort: the comparison is a total order, so this is the original's sort
  for (let a = 1; a < timeline.length; a++) {
    const t = timeline[a] ?? NO_TONE;
    let b = a;
    let p = timeline[b - 1] ?? NO_TONE;
    let moving = before(t, p);
    while (moving) {
      timeline[b] = p;
      b -= 1;
      p = timeline[b - 1] ?? NO_TONE;
      moving = b > 0 && before(t, p);
    }
    timeline[b] = t;
  }

  let voices = [];   // oldest first
  let next = 0;
  const outs = [];
  for (let k = 0; k < ops.length; k++) outs.push(0);
  const scale = bits >= 24 ? 0 : Math.pow(2, bits - 1) - 1;   // 0: no bit crush
  let peak = 0;
  let clipped = 0;

  for (let n = 0; n < frames; n++) {
    let t = timeline[next] ?? NO_TONE;
    let starting = next < timeline.length && t.start === n;
    while (starting) {
      if (voices.length >= cap) voices = withoutFirst(voices);   // steal the oldest, with no release
      const hz = noteHz(t.note);
      const envs = [];
      const turns = [];
      const steps = [];
      const prev = [];
      const amps = [];
      for (let k = 0; k < ops.length; k++) {
        const op = ops[k] ?? NO_OP;
        envs.push(makeEnv(op.env, sr));
        turns.push(0);
        steps.push(opHz(op, hz) / sr);
        prev.push(0);
        amps.push(op.level * (1 - op.vel + op.vel * t.velocity));
      }
      voices.push({ end: t.end, released: false, envs: envs, turns: turns, step: steps, prev: prev, amp: amps });
      next += 1;
      t = timeline[next] ?? NO_TONE;
      starting = next < timeline.length && t.start === n;
    }
    let mix = 0;
    const after = [];
    for (const v of voices) {
      let released = v.released;
      if (!released && n >= v.end) {
        released = true;
        for (let k = 0; k < v.envs.length; k++) v.envs[k] = release(v.envs[k] ?? NO_ENV);
      }
      for (let k = 0; k < ops.length; k++) {
        const op = ops[k] ?? NO_OP;
        let mod = op.feedback * (v.prev[k] ?? 0);
        for (const c of cables) {
          if (c.into === k) mod += c.amount * (outs[c.from] ?? 0);
        }
        const s = stepEnv(v.envs[k] ?? NO_ENV);
        v.envs[k] = s.env;
        const y = s.level * (v.amp[k] ?? 0) * Math.sin(TWO_PI * (v.turns[k] ?? 0) + mod);
        outs[k] = y;
        v.prev[k] = y;
        let turn = (v.turns[k] ?? 0) + (v.step[k] ?? 0);
        turn -= Math.floor(turn);
        v.turns[k] = turn;
        if (op.heard) mix += y;
      }
      after.push({ end: v.end, released: released, envs: v.envs, turns: v.turns, step: v.step, prev: v.prev, amp: v.amp });
    }
    let out = gain * mix;
    const mag = Math.abs(out);
    if (mag > peak) peak = mag;
    if (mag > 1) {
      clipped += 1;
      out = out < 0 ? -1 : 1;
    }
    samples[n] = scale > 0 ? Math.round(out * scale) / scale : out;
    const kept = [];
    for (const v of after) {
      if (!quiet(v)) kept.push(v);
    }
    voices = kept;
  }
  return { samples: samples, peak: peak, clipped: clipped };
}
