// The sound, as defined: operators, exponential envelopes, voices that steal the oldest.
// Everything here is a pure function of a patch and a list of notes.
import { sinTurns, exp, noteHz } from "./mathk.js";
import { orderedOps } from "./patch.js";

export const BLOCK = 128;           // what a worklet would call us with
const FLOOR = 0.0001;               // a release below this frees its voice

const coef = (time, sampleRate) => (time <= 0 ? 1 : 1 - exp(-1 / (time * sampleRate)));

function makeEnv(spec, sampleRate) {
  return {
    level: 0, stage: "attack", spec,
    a: coef(spec.attack, sampleRate), d: coef(spec.decay, sampleRate), r: coef(spec.release, sampleRate),
  };
}

function stepEnv(e) {
  if (e.stage === "attack") {
    e.level += (1 - e.level) * e.a;
    if (e.level >= 0.999) e.stage = "decay";
  } else if (e.stage === "decay") {
    e.level += (e.spec.sustain - e.level) * e.d;
  } else if (e.stage === "release") {
    e.level += (0 - e.level) * e.r;
  }
  return e.level;
}

// Plain array of `frames` samples from time 0, for `notes` of { note, velocity, start, duration }.
export function renderPatch(patch, notes, frames) {
  const sr = patch.sampleRate;
  const ops = orderedOps(patch);
  const index = {};
  ops.forEach((o, i) => { index[o.name] = i; });
  const feeders = ops.map((o) => patch.mods.filter(([, to]) => to === o.name).map(([from]) => index[from]));
  const timeline = notes
    .map((n, i) => {
      const start = Math.round(n.start * sr);
      return { n, i, start, end: Math.max(start, Math.round((n.start + n.duration) * sr)) };
    })
    .filter((t) => t.start < frames)
    .sort((x, y) => x.start - y.start || x.i - y.i);

  const out = new Array(frames);
  const voices = [];       // oldest first
  let next = 0;
  const outs = new Array(ops.length).fill(0);

  const startVoice = (t) => {
    const hz = noteHz(t.n.note);
    voices.push({
      t, velocity: t.n.velocity,
      envs: ops.map((o) => makeEnv(o.env, sr)),
      turns: ops.map(() => 0),
      step: ops.map((o) => (o.ratio * hz) / sr),
      prev: ops.map(() => 0),
      released: false,
    });
  };

  for (let block = 0; block < frames; block += BLOCK) {
    const stop = Math.min(frames, block + BLOCK);
    for (let n = block; n < stop; n++) {
      while (next < timeline.length && timeline[next].start === n) {
        if (voices.length >= patch.voices) voices.shift();   // steal the oldest, no release
        startVoice(timeline[next]);
        next += 1;
      }
      let mix = 0;
      for (const v of voices) {
        if (!v.released && n >= v.t.end) {
          v.released = true;
          for (const e of v.envs) e.stage = "release";
        }
        let sum = 0;
        for (let k = 0; k < ops.length; k++) {
          const level = stepEnv(v.envs[k]);
          let mod = 0;
          for (const f of feeders[k]) mod += outs[f];
          const phase = sinTurns(v.turns[k] + (mod + ops[k].feedback * v.prev[k]) / 6.283185307179586);
          const y = level * ops[k].level * phase;
          outs[k] = y;
          v.prev[k] = y;
          v.turns[k] += v.step[k];
          v.turns[k] -= Math.floor(v.turns[k]);
          if (ops[k].heard) sum += y;
        }
        mix += v.velocity * sum;
      }
      out[n] = Math.max(-1, Math.min(1, 0.5 * mix));
      for (let i = voices.length - 1; i >= 0; i--) {
        const v = voices[i];
        if (v.released && v.envs.every((e) => e.level < FLOOR)) voices.splice(i, 1);
      }
    }
  }
  return out;
}
