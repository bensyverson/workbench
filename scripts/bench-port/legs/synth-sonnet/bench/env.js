// An ADSR envelope, one pole per stage. A stage's time is how long it takes to cover 99.9% of
// its distance (60 dB).
const LN_1000 = 6.907755278982137;

export const coef = (time, rate) => (time <= 0 ? 1 : 1 - Math.exp(-LN_1000 / (time * rate)));

export function makeEnv(spec, rate) {
  return { level: 0, stage: "attack", spec: spec, a: coef(spec.attack, rate), d: coef(spec.decay, rate), r: coef(spec.release, rate) };
}

export function release(e) {
  return { level: e.level, stage: "release", spec: e.spec, a: e.a, d: e.d, r: e.r };
}

// Where a level heads in one sample, before the attack's ceiling. Stages: 0 attack, 1 decay, 2 release.
export function rawLevel(level, stage, sustain, a, d, r) {
  if (stage === 0) return level + (1.001 - level) * a;
  if (stage === 1) return level + (sustain - level) * d;
  return level - level * r;
}

const stageCode = (stage) => (stage === "attack" ? 0 : stage === "decay" ? 1 : 2);

// The envelope after one more sample.
export function advance(e) {
  const raw = rawLevel(e.level, stageCode(e.stage), e.spec.sustain, e.a, e.d, e.r);
  const done = e.stage === "attack" && raw >= 1;
  return { level: done ? 1 : raw, stage: done ? "decay" : e.stage, spec: e.spec, a: e.a, d: e.d, r: e.r };
}

export function stepEnv(e) {
  const next = advance(e);
  return { level: next.level, env: next };
}

// The envelope's shape for a note held `hold` seconds: `points` levels over `hold + tail` seconds.
export function shape(spec, hold, tail, points) {
  const span = hold + tail;
  const rate = points / span;
  let e = makeEnv(spec, rate);
  const out = [];
  for (let i = 0; i < points; i++) {
    if (i / rate >= hold && e.stage !== "release") e = release(e);
    e = advance(e);
    out.push(e.level);
  }
  return out;
}
