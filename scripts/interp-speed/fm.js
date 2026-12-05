// One FM voice, rendered per sample: the same arithmetic as fm.bench, written as the synth's own
// JavaScript is (examples/gallery/fm-synth/fm/synth.js and env.js, for one voice).

const TWO_PI = 6.283185307179586;
const LN_1000 = 6.907755278982137;

/** @typedef {{ ratio: number, level: number, attack: number, decay: number, sustain: number, release: number }} Op */
/** @typedef {{ level: number, stage: string, a: number, d: number, r: number, sustain: number }} Env */

/** @type {(time: number, rate: number) => number} */
const coef = (time, rate) => (time <= 0 ? 1 : 1 - Math.exp(-LN_1000 / (time * rate)));

/** @param {Op} o @param {number} rate @returns {Env} */
function makeEnv(o, rate) {
  return { level: 0, stage: "attack", a: coef(o.attack, rate), d: coef(o.decay, rate), r: coef(o.release, rate), sustain: o.sustain };
}

/** @param {Env} e */
function stepEnv(e) {
  if (e.stage === "attack") {
    e.level += (1.001 - e.level) * e.a;
    if (e.level >= 1) { e.level = 1; e.stage = "decay"; }
  } else if (e.stage === "decay") {
    e.level += (e.sustain - e.level) * e.d;
  } else if (e.stage === "release") {
    e.level -= e.level * e.r;
  }
  return e.level;
}

/** @type {Op[]} */
const OPS = [
  { ratio: 1, level: 1, attack: 0.01, decay: 0.3, sustain: 0.6, release: 0.4 },
  { ratio: 2, level: 1.5, attack: 0.02, decay: 0.5, sustain: 0.4, release: 0.3 },
  { ratio: 3.5, level: 0.8, attack: 0.005, decay: 0.2, sustain: 0.2, release: 0.2 },
  { ratio: 7, level: 0.5, attack: 0.001, decay: 0.1, sustain: 0.1, release: 0.1 },
];

/**
 * Renders `seconds` of one note at `hz`, held for 70% of the time: { sum, peak, count }.
 * @param {number} hz @param {number} seconds @param {number} sr
 */
export function voice(hz, seconds, sr) {
  const ops = OPS;
  const feedback = 0.3;
  const envs = ops.map((o) => makeEnv(o, sr));
  const turns = ops.map(() => 0);
  const step = ops.map((o) => o.ratio * hz / sr);
  const outs = ops.map(() => 0);
  const frames = Math.floor(seconds * sr);
  const held = Math.floor(seconds * sr * 0.7);
  const samples = [];
  let sum = 0;
  let peak = 0;
  for (let n = 0; n < frames; n++) {
    if (n === held) for (const e of envs) e.stage = "release";
    let mix = 0;
    for (let k = 3; k >= 0; k--) {
      const md = k === 3 ? feedback * outs[3] : outs[k + 1];
      const y = stepEnv(envs[k]) * ops[k].level * Math.sin(TWO_PI * turns[k] + md);
      outs[k] = y;
      turns[k] += step[k];
      turns[k] -= Math.floor(turns[k]);
      if (k === 0) mix += y;
    }
    samples.push(mix);
    sum += mix;
    peak = Math.max(peak, Math.abs(mix));
  }
  return { sum, peak, count: samples.length };
}
