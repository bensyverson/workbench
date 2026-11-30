import { defineRuntime } from "kit/define";
import { pianoroll } from "./pianoroll.grammar.js";
import { pitchName, pitchNumber } from "./pianoroll.dialect.js";

const covers = (note, beat, pitch) => note.pitch === pitch && beat >= note.start && beat < note.start + note.length;

// A click on a cell: remove the note covering it, or add a one-beat note.
function click(notes, [x, y], state) {
  const beat = Math.floor(x);
  const pitch = Math.round(y);
  if (beat < 0 || beat >= state.beats || !state.rows.some((r) => r.pitch === pitch)) return notes;
  if (notes.some((n) => covers(n, beat, pitch))) return notes.filter((n) => !covers(n, beat, pitch));
  return [...notes, { pitch, start: beat, length: 1 }];
}

// A drag of a note's end: whole beats, at least 1, no further than the next note of its pitch or the pattern's end.
function stretch(notes, [start, pitch, end], state) {
  const note = notes.find((n) => n.pitch === pitch && n.start === start);
  if (note === undefined) return notes;
  let limit = state.beats;
  for (const n of notes) if (n.pitch === pitch && n.start > start && n.start < limit) limit = n.start;
  const length = Math.min(limit - start, Math.max(1, Math.round(end) - start));
  return length === note.length ? notes : notes.map((n) => (n === note ? { ...n, length } : n));
}

export const pianorollRuntime = defineRuntime(pianoroll, {
  clock: () => ({ frame: true }),
  init: (record) => {
    const low = pitchNumber(record.range.low);
    const high = pitchNumber(record.range.high);
    const rows = [];
    for (let pitch = high; pitch >= low; pitch--) {
      const label = pitchName(pitch);
      rows.push({ pitch, label, sharp: label.includes("#") });
    }
    return {
      beats: record.beats,
      tempo: record.tempo,
      group: record.group ?? 4,
      playhead: 0,
      rows,
      notes: (record.note ?? []).map(([pitch, { at, beats }]) => ({ pitch: pitchNumber(pitch), start: at, length: beats })),
    };
  },
  step(state, { T, inputs }) {
    const edits = [
      ...inputs.cell.map((record) => ({ record, apply: click })),
      ...inputs.stretch.map((record) => ({ record, apply: stretch })),
    ].sort((a, b) => a.record.$T - b.record.$T);
    let notes = state.notes;
    for (const { record, apply } of edits) notes = apply(notes, record.value, state);
    return { ...state, notes, playhead: ((T * state.tempo) / 60) % state.beats };
  },
  events: { in: { cell: 64, stretch: 64 } },
});
