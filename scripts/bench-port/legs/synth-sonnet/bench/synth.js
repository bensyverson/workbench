// The sound: operators, per-operator envelopes, cables, voices that steal the oldest.
import { noteHz, opHz } from "./pitch.js";
import { orderedOps } from "./patch.js";
import { coef, rawLevel } from "./env.js";

const TWO_PI = 6.283185307179586;
const MAX_SECONDS = 20;

// The phrase as it sounds: transposed, and stretched in time, in seconds.
export function schedule(patch, notes) {
  const transpose = patch.settings.transpose;
  const stretch = patch.settings.stretch;
  const out = [];
  for (const n of notes) {
    out.push({ note: Math.max(0, Math.min(127, n.note + transpose)), velocity: n.velocity, start: n.start * stretch, duration: n.duration * stretch });
  }
  return out;
}

export function lengthOf(patch, notes) {
  let end = 0;
  for (const n of notes) end = Math.max(end, n.start + n.duration);
  let tail = 0;
  for (const o of patch.ops) tail = Math.max(tail, o.env.release);
  return Math.min(MAX_SECONDS, end + 1.4 * tail + 0.05);
}

// The notes that start inside the render, by start sample, ties in phrase order (an insertion sort).
function timelineOf(notes, sr, frames) {
  const line = [];
  for (const n of notes) {
    const start = Math.round(n.start * sr);
    if (!(start < frames)) continue;
    const t = { note: n.note, velocity: n.velocity, start: start, end: Math.max(start, Math.round((n.start + n.duration) * sr)) };
    line.push(t);
    let at = line.length - 1;
    while (at > 0) {
      const before = line[at - 1] ?? t;
      if (!(before.start > t.start)) break;
      line[at] = before;
      at -= 1;
    }
    line[at] = t;
  }
  return line;
}

export function renderPatch(patch, notes, frames) {
  const sr = patch.settings.sampleRate;
  const cap = patch.settings.voices;
  const gain = patch.settings.gain;
  const bits = patch.settings.bits;
  const ops = orderedOps(patch);
  const samples = [];
  if (ops == null) {
    for (let i = 0; i < frames; i++) samples.push(0);
    return { samples: samples, peak: 0, clipped: 0 };
  }
  const K = ops.length;

  // Per operator. The cables into operator k are feed*[feedStart[k] .. feedStart[k + 1]).
  const feedStart = [0];
  const feedFrom = [0];
  const feedAmount = [0];
  feedFrom.pop();
  feedAmount.pop();
  const attackCoef = [];
  const decayCoef = [];
  const releaseCoef = [];
  const outs = [];
  for (const o of ops) {
    for (const m of patch.mods) {
      if (m.to === o.name && m.amount > 0) {
        let from = -1;
        for (let i = 0; i < ops.length; i++) {
          const other = ops[i];
          if (other != null && other.name === m.from) from = i;
        }
        feedFrom.push(from);
        feedAmount.push(m.amount);
      }
    }
    feedStart.push(feedFrom.length);
    attackCoef.push(coef(o.env.attack, sr));
    decayCoef.push(coef(o.env.decay, sr));
    releaseCoef.push(coef(o.env.release, sr));
    outs.push(0);
  }

  const timeline = timelineOf(notes, sr, frames);

  // Voices live in slots. live[0 .. count) are the slots sounding, oldest first.
  const live = [0];
  live.pop();
  const free = [0];
  free.pop();
  const ends = [0];
  ends.pop();
  const released = [false];
  released.pop();
  // Per slot and operator, at slot * K + k.
  const level = [0];
  level.pop();
  const stage = [0];
  stage.pop();
  const turns = [0];
  turns.pop();
  const step = [0];
  step.pop();
  const prev = [0];
  prev.pop();
  const amp = [0];
  amp.pop();

  let next = 0;
  const scale = bits >= 24 ? 0 : Math.pow(2, bits - 1) - 1;
  let peak = 0;
  let clipped = 0;

  for (let n = 0; n < frames; n++) {
    while (next < timeline.length) {
      const t = timeline[next];
      if (t == null || t.start !== n) break;
      if (live.length >= cap && live.length > 0) {
        // steal the oldest, with no release
        free.push(live[0] ?? 0);
        for (let i = 1; i < live.length; i++) live[i - 1] = live[i] ?? 0;
        live.pop();
      }
      let slot = ends.length;
      if (free.length > 0) {
        slot = free.pop() ?? 0;
      } else {
        ends.push(0);
        released.push(false);
        for (let k = 0; k < K; k++) {
          level.push(0);
          stage.push(0);
          turns.push(0);
          step.push(0);
          prev.push(0);
          amp.push(0);
        }
      }
      ends[slot] = t.end;
      released[slot] = false;
      const hz = noteHz(t.note);
      let j = slot * K;
      for (const o of ops) {
        level[j] = 0;
        stage[j] = 0;
        turns[j] = 0;
        step[j] = opHz(o, hz) / sr;
        prev[j] = 0;
        amp[j] = o.level * (1 - o.vel + o.vel * t.velocity);
        j += 1;
      }
      live.push(slot);
      next += 1;
    }
    let mix = 0;
    for (const slot of live) {
      const base = slot * K;
      if (!(released[slot] ?? false) && n >= (ends[slot] ?? 0)) {
        released[slot] = true;
        for (let k = 0; k < K; k++) stage[base + k] = 2;
      }
      let k = 0;
      for (const o of ops) {
        const j = base + k;
        let mod = o.feedback * (prev[j] ?? 0);
        const stop = feedStart[k + 1] ?? 0;
        for (let c = feedStart[k] ?? 0; c < stop; c++) mod += (feedAmount[c] ?? 0) * (outs[feedFrom[c] ?? 0] ?? 0);
        const now = stage[j] ?? 0;
        let y = rawLevel(level[j] ?? 0, now, o.env.sustain, attackCoef[k] ?? 0, decayCoef[k] ?? 0, releaseCoef[k] ?? 0);
        if (now === 0 && y >= 1) {
          y = 1;
          stage[j] = 1;
        }
        level[j] = y;
        const t = turns[j] ?? 0;
        const sound = y * (amp[j] ?? 0) * Math.sin(TWO_PI * t + mod);
        outs[k] = sound;
        prev[j] = sound;
        const turned = t + (step[j] ?? 0);
        turns[j] = turned - Math.floor(turned);
        if (o.heard) mix += sound;
        k += 1;
      }
    }
    let out = gain * mix;
    const mag = Math.abs(out);
    if (mag > peak) peak = mag;
    if (mag > 1) {
      clipped += 1;
      out = out < 0 ? -1 : 1;
    }
    samples.push(scale > 0 ? Math.round(out * scale) / scale : out);
    // drop the released voices that have died away, keeping the others in order
    let kept = 0;
    for (let i = 0; i < live.length; i++) {
      const slot = live[i];
      let dead = released[slot] ?? false;
      for (let k = 0; dead && k < K; k++) {
        if (!((level[slot * K + k] ?? 0) < 0.0005)) dead = false;
      }
      if (dead) {
        free.push(slot);
      } else {
        live[kept] = slot;
        kept += 1;
      }
    }
    while (live.length > kept) live.pop();
  }
  return { samples: samples, peak: peak, clipped: clipped };
}
