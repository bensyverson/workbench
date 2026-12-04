// @ts-nocheck
// The synth reference: env.js. A record's fields cannot be assigned, so each change makes a new envelope.
const LN_1000 = 6.907755278982137;

const coef = (time, rate) => (time <= 0 ? 1 : 1 - Math.exp(-LN_1000 / (time * rate)));

// Every envelope's stage comes from here, so each record has the one type with the three names. Written as literals,
// a made envelope's stage is only "attack", which no other envelope can be stored over; returned from separate
// returns, three literals make a union whose `level` cannot be read; and a `let` given a second name is a plain string.
const stageOf = (k) => (k === 0 ? "attack" : k === 1 ? "decay" : "release");

export const makeEnv = (spec, rate) => ({ level: 0, stage: stageOf(0), spec, a: coef(spec.attack, rate), d: coef(spec.decay, rate), r: coef(spec.release, rate) });

export const release = (e) => ({ level: e.level, stage: stageOf(2), spec: e.spec, a: e.a, d: e.d, r: e.r });

const stageIndex = (stage) => (stage === "attack" ? 0 : stage === "decay" ? 1 : 2);

// The envelope after one more sample; its level is what the original's call returns.
export function stepEnv(e) {
  let level = e.level;
  let k = stageIndex(e.stage);
  if (k === 0) {
    level += (1.001 - level) * e.a;
    if (level >= 1) { level = 1; k = 1; }
  } else if (k === 1) {
    level += (e.spec.sustain - level) * e.d;
  } else {
    level -= level * e.r;
  }
  return { level, stage: stageOf(k), spec: e.spec, a: e.a, d: e.d, r: e.r };
}

export function shape(spec, hold, tail, points) {
  const span = hold + tail;
  const rate = points / span;
  let e = makeEnv(spec, rate);
  const out = [];
  for (let i = 0; i < points; i++) {
    if (i / rate >= hold && e.stage !== "release") e = release(e);
    e = stepEnv(e);
    out.push(e.level);
  }
  return out;
}
