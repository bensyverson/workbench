// ADSR envelope (original/env.js).
const LN_1000 = 6.907755278982137;

function coef(time, rate) {
  return time <= 0 ? 1 : 1 - Math.exp(-LN_1000 / (time * rate));
}

export function makeEnv(spec, rate) {
  return { level: 0, stage: "attack", spec: spec, a: coef(spec.attack, rate), d: coef(spec.decay, rate), r: coef(spec.release, rate) };
}

// The envelope as the call leaves it (the original sets e.stage).
export function release(e) {
  return { level: e.level, stage: "release", spec: e.spec, a: e.a, d: e.d, r: e.r };
}

// The level after one more sample, and the envelope after it. Each stage's step is computed and one is picked,
// so the result has one exit and its stage is one value (a `let` would widen the stage to a string).
export function stepEnv(e) {
  const isAttack = e.stage === "attack";
  const isDecay = e.stage === "decay";
  const atk = e.level + (1.001 - e.level) * e.a;
  const dec = e.level + (e.spec.sustain - e.level) * e.d;
  const rel = e.level - e.level * e.r;
  const ended = isAttack && atk >= 1;
  const level = ended ? 1 : isAttack ? atk : isDecay ? dec : rel;
  const stage = ended ? "decay" : e.stage;
  return { level: level, env: { level: level, stage: stage, spec: e.spec, a: e.a, d: e.d, r: e.r } };
}

// The envelope's shape for a note held `hold` seconds: `points` levels over `hold + tail` seconds.
export function shape(spec, hold, tail, points) {
  const span = hold + tail;
  const rate = points / span;
  let e = makeEnv(spec, rate);
  const out = [];
  for (let i = 0; i < points; i++) {
    if (i / rate >= hold && e.stage !== "release") e = release(e);
    const s = stepEnv(e);
    e = s.env;
    out.push(s.level);
  }
  return out;
}
