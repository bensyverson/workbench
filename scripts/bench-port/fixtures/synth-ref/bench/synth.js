// @ts-nocheck
// The synth reference: synth.js. Voices, envelopes and phases are the same per-sample state as the original's, held in
// lists the render changes in place; what the original assigns to a record is a new record stored back in its list.
import { noteHz, opHz } from "./pitch.js";
import { ordered } from "./patch.js";
import { makeEnv, stepEnv, release } from "./env.js";

const TWO_PI = 6.283185307179586;
const MAX_SECONDS = 20;

export const schedule = (patch, notes) => scheduled(patch.settings, notes);

export function scheduled(settings, notes) {
  const out = [];
  for (let i = 0; i < notes.length; i++) {
    const n = notes[i];
    out.push({
      note: Math.max(0, Math.min(127, n.note + settings.transpose)), velocity: n.velocity,
      start: n.start * settings.stretch, duration: n.duration * settings.stretch,
    });
  }
  return out;
}

export const lengthOf = (patch, notes) => lengthIn(patch.ops, notes);

export function lengthIn(ops, notes) {
  let end = 0;
  for (let i = 0; i < notes.length; i++) end = Math.max(end, notes[i].start + notes[i].duration);
  let tail = 0;
  for (let i = 0; i < ops.length; i++) tail = Math.max(tail, ops[i].env.release);
  return Math.min(MAX_SECONDS, end + 1.4 * tail + 0.05);
}

// The notes that start inside the render, by start, then by their place (an insertion sort: there is no `sort`).
function timelineOf(notes, sr, frames) {
  const out = [];
  for (let i = 0; i < notes.length; i++) {
    const n = notes[i];
    const start = Math.round(n.start * sr);
    if (start >= frames) continue;
    const t = { n, start, end: Math.max(start, Math.round((n.start + n.duration) * sr)) };
    out.push(t);
    let j = out.length - 1;
    while (j > 0) {
      const before = out[j - 1];
      if (before == null || before.start <= t.start) break;
      out[j] = before;
      j -= 1;
    }
    out[j] = t;
  }
  return out;
}

// The cables into each operator, in the operators' order: operator k's are items first[k] up to first[k + 1].
function cablesOf(ops, mods) {
  const first = [0];
  const cables = [{ from: 0, amount: 0 }];
  cables.pop();
  for (let k = 0; k < ops.length; k++) {
    for (let i = 0; i < mods.length; i++) {
      const m = mods[i];
      if (m.to !== ops[k].name || !(m.amount > 0)) continue;
      for (let f = 0; f < ops.length; f++) if (ops[f].name === m.from) cables.push({ from: f, amount: m.amount });
    }
    first.push(cables.length);
  }
  return { first, cables };
}

function voiceOf(ops, t, sr) {
  const hz = noteHz(t.n.note);
  const envs = [];
  const turns = [];
  const step = [];
  const prev = [];
  const amp = [];
  for (let k = 0; k < ops.length; k++) {
    const o = ops[k];
    envs.push(makeEnv(o.env, sr));
    turns.push(0);
    step.push(opHz(o, hz) / sr);
    prev.push(0);
    amp.push(o.level * (1 - o.vel + o.vel * t.n.velocity));
  }
  return { end: t.end, released: false, envs, turns, step, prev, amp };
}

// `voices.shift()`
function dropOldest(voices) {
  for (let i = 1; i < voices.length; i++) voices[i - 1] = voices[i];
  voices.pop();
}

function silent(envs) {
  for (let k = 0; k < envs.length; k++) if (!(envs[k].level < 0.0005)) return false;
  return true;
}

export const renderPatch = (patch, notes, frames) => rendered(patch.settings, patch.ops, patch.mods, notes, frames);

export function rendered(settings, given, mods, notes, frames) {
  const sr = settings.sampleRate;
  const cap = settings.voices;
  const gain = settings.gain;
  const bits = settings.bits;
  const sorted = ordered(given, mods);
  const samples = [];
  if (!sorted.ok) {
    for (let n = 0; n < frames; n++) samples.push(0);
    return { samples, peak: 0, clipped: 0 };
  }
  const ops = sorted.ops;
  const feeders = cablesOf(ops, mods);
  const timeline = timelineOf(notes, sr, frames);
  const outs = [];
  for (let k = 0; k < ops.length; k++) outs.push(0);
  const scale = bits >= 24 ? 0 : Math.pow(2, bits - 1) - 1;
  let peak = 0;
  let clipped = 0;
  let next = 0;
  const voices = [];

  for (let n = 0; n < frames; n++) {
    while (next < timeline.length) {
      const t = timeline[next];
      if (t == null || t.start !== n) break;
      if (voices.length >= cap && voices.length > 0) dropOldest(voices);
      voices.push(voiceOf(ops, t, sr));
      next += 1;
    }
    let mix = 0;
    for (let i = 0; i < voices.length; i++) {
      // only a `const` narrows, so the `let` takes it after the check
      const at = voices[i];
      if (at == null) continue;
      let v = at;
      const envs = v.envs;
      if (!v.released && n >= v.end) {
        v = { end: v.end, released: true, envs, turns: v.turns, step: v.step, prev: v.prev, amp: v.amp };
        voices[i] = v;
        for (let k = 0; k < envs.length; k++) envs[k] = release(envs[k]);
      }
      const turns = v.turns;
      const prev = v.prev;
      for (let k = 0; k < ops.length; k++) {
        const op = ops[k];
        let mod = op.feedback * (prev[k] ?? 0);
        const to = feeders.first[k + 1] ?? 0;
        for (let c = feeders.first[k] ?? 0; c < to; c++) {
          const cable = feeders.cables[c];
          if (cable != null) mod += cable.amount * (outs[cable.from] ?? 0);
        }
        const env = envs[k];
        if (env == null) continue;
        const stepped = stepEnv(env);
        envs[k] = stepped;
        const turn = turns[k] ?? 0;
        const y = stepped.level * (v.amp[k] ?? 0) * Math.sin(TWO_PI * turn + mod);
        outs[k] = y;
        prev[k] = y;
        const moved = turn + (v.step[k] ?? 0);
        turns[k] = moved - Math.floor(moved);
        if (op.heard) mix += y;
      }
    }
    let out = gain * mix;
    const mag = Math.abs(out);
    if (mag > peak) peak = mag;
    if (mag > 1) { clipped += 1; out = out < 0 ? -1 : 1; }
    samples.push(scale > 0 ? Math.round(out * scale) / scale : out);
    let kept = 0;
    for (let i = 0; i < voices.length; i++) {
      const v = voices[i];
      if (v == null || (v.released && silent(v.envs))) continue;
      voices[kept] = v;
      kept += 1;
    }
    while (voices.length > kept) voices.pop();
  }
  return { samples, peak, clipped };
}
