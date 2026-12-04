// Pitch helpers (original/pitch.js).
const NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

export function noteHz(note) {
  return 440 * Math.pow(2, (note - 69) / 12);
}

export function opHz(op, hz) {
  return op.fixed > 0 ? op.fixed : op.ratio * hz * Math.pow(2, op.detune / 1200);
}

// An integer as its decimal text, the way JavaScript's String(n) writes it (CPU tier: it builds a list of codes).
function intText(v) {
  const digits = [];
  let x = Math.abs(v);
  let more = true;
  while (more) {
    digits.push(48 + (x % 10));
    x = Math.floor(x / 10);
    more = x > 0;
  }
  const codes = [];
  if (v < 0) codes.push(45);
  for (let i = digits.length - 1; i >= 0; i--) codes.push(digits[i] ?? 48);
  return fromUtf16Codes(codes, 0);
}

export function noteName(note) {
  const n = Math.round(note);
  const pc = ((n % 12) + 12) % 12;
  return (NAMES[pc] ?? "") + intText(Math.floor(n / 12) - 1);
}
