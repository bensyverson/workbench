// @ts-nocheck
// The synth reference: pitch.js.
const NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

export const noteHz = (note) => 440 * Math.pow(2, (note - 69) / 12);

export const noteName = (note) => (NAMES[((Math.round(note) % 12) + 12) % 12] ?? "") + (Math.floor(Math.round(note) / 12) - 1);

export const opHz = (op, hz) => (op.fixed > 0 ? op.fixed : op.ratio * hz * Math.pow(2, op.detune / 1200));
