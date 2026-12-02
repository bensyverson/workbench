// An ADSR envelope, one pole per stage. A stage's time is how long it takes to cover 99.9% of
// its distance (60 dB), so "release 0.3" means silent to the ear after about 0.3 s.
const LN_1000 = 6.907755278982137;

const coef = (time, rate) => (time <= 0 ? 1 : 1 - Math.exp(-LN_1000 / (time * rate)));

export function makeEnv(spec, rate) {
  return { level: 0, stage: "attack", spec, a: coef(spec.attack, rate), d: coef(spec.decay, rate), r: coef(spec.release, rate) };
}

export function release(e) { e.stage = "release"; }

// The level after one more sample.
export function stepEnv(e) {
  if (e.stage === "attack") {
    e.level += (1.001 - e.level) * e.a;   // aim a hair high so the stage ends in finite time
    if (e.level >= 1) { e.level = 1; e.stage = "decay"; }
  } else if (e.stage === "decay") {
    e.level += (e.spec.sustain - e.level) * e.d;
  } else if (e.stage === "release") {
    e.level -= e.level * e.r;
  }
  return e.level;
}

// The envelope's shape for a note held `hold` seconds: `points` levels over `hold + tail`
// seconds, played at a virtual rate so a picture needs no real render.
export function shape(spec, hold, tail, points) {
  const span = hold + tail;
  const rate = points / span;
  const e = makeEnv(spec, rate);
  const out = [];
  for (let i = 0; i < points; i++) {
    if (i / rate >= hold && e.stage !== "release") release(e);
    out.push(stepEnv(e));
  }
  return out;
}
