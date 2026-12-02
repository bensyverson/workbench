// Pitch helpers shared by the Grammar's checks, the renderer and the views.
const NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

// Equal temperament: MIDI note number to hertz (A4 = 69 = 440 Hz).
export const noteHz = (note) => 440 * Math.pow(2, (note - 69) / 12);

export const noteName = (note) => `${NAMES[((Math.round(note) % 12) + 12) % 12]}${Math.floor(Math.round(note) / 12) - 1}`;

// An operator's frequency for a note of `hz`: a fixed frequency wins, else ratio times hz, detuned.
export const opHz = (op, hz) => (op.fixed > 0 ? op.fixed : op.ratio * hz * Math.pow(2, op.detune / 1200));

// Where a keyboard's first key sits, and how many keys the Control has (fm.ui.js).
export const KEYS_FIRST = 48;
export const KEYS_COUNT = 25;
