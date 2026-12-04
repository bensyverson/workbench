const NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

export const noteHz = (note) => 440 * Math.pow(2, (note - 69) / 12);

export const opHz = (op, hz) => (op.fixed > 0 ? op.fixed : op.ratio * hz * Math.pow(2, op.detune / 1200));

export function noteName(note) {
  const whole = Math.round(note);
  const letter = NOTE_NAMES[((whole % 12) + 12) % 12] ?? "";
  return letter + (Math.floor(whole / 12) - 1);
}
