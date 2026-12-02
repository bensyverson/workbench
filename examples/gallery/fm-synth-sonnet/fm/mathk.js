// sin, exp and pow2 in the kit's subset (plus, minus, times, divide, Math.floor and loops
// of fixed length), so every engine rounds them the same way. Taylor series after a range
// reduction; the error stays below 1e-14 on the ranges a note uses.
const TWO_PI = 6.283185307179586;
const HALF_PI = 1.5707963267948966;
const PI = 3.141592653589793;
const LN2 = 0.6931471805599453;

// sine of an angle given in turns (1 turn = 2 pi radians), so a long note loses no digits
// to a huge radian count: the fraction of a turn is exact before it is multiplied.
export function sinTurns(turns) {
  const frac = turns - Math.floor(turns + 0.5);   // -0.5 .. 0.5
  return sinRad(frac * TWO_PI);
}

export function sinRad(x) {
  let r = x - Math.floor(x / TWO_PI + 0.5) * TWO_PI;   // -pi .. pi
  if (r > HALF_PI) r = PI - r;
  else if (r < -HALF_PI) r = -PI - r;
  const r2 = r * r;
  let term = r;
  let sum = r;
  for (let k = 1; k <= 11; k++) {
    term = (-term * r2) / ((2 * k) * (2 * k + 1));
    sum = sum + term;
  }
  return sum;
}

export function cosRad(x) { return sinRad(x + HALF_PI); }

export function exp(x) {
  const k = Math.floor(x / LN2 + 0.5);
  const r = x - k * LN2;   // -ln2/2 .. ln2/2
  let term = 1;
  let sum = 1;
  for (let n = 1; n <= 16; n++) {
    term = (term * r) / n;
    sum = sum + term;
  }
  let scale = 1;
  const steps = k < 0 ? -k : k;
  for (let i = 0; i < steps; i++) scale = k < 0 ? scale / 2 : scale * 2;
  return sum * scale;
}

export const pow2 = (x) => exp(x * LN2);

// Equal temperament: MIDI note number to hertz.
export const noteHz = (note) => 440 * pow2((note - 69) / 12);
