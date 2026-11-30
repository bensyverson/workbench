import { defineRuntime } from "kit/define";
import { roll } from "./pianoroll.grammar.js";

const IDS = 128;   // note ids are 0 to 127, the most a triggers Control's count takes

export const pianorollRuntime = defineRuntime(roll, {
  clock: () => ({ frame: true }),
  init: (record) => ({
    span: record.span,
    bpm: record.tempo,
    low: record.range.low,
    high: record.range.high,
    playhead: 0,
    notes: (record.note ?? []).map((n, i) => ({
      id: i,
      pitch: n.pitch,
      start: n.start,
      length: n.length,
    })),
  }),
  step(state, { T, inputs }) {
    let notes = state.notes.slice();
    for (const rec of inputs.cell) {
      const beat = rec.index;
      const pitch = rec.velocity;
      if (beat < 0 || beat >= state.span || pitch < state.low || pitch > state.high) continue;
      // A click: remove the note that covers this cell, else add a one-beat note here.
      const i = notes.findIndex((n) => n.pitch === pitch && n.start <= beat && beat < n.start + n.length);
      if (i >= 0) {
        notes.splice(i, 1);
      } else if (notes.length < IDS) {
        const taken = notes.map((n) => n.id);
        let id = 0;
        while (taken.includes(id)) id++;
        notes.push({ id, pitch, start: beat, length: 1 });
      }
    }
    for (const rec of inputs.handle) {
      // A length handle: resize the note with this id, within the pattern and clear of the next
      // note on its pitch.
      const i = notes.findIndex((n) => n.id === rec.index);
      if (i < 0) continue;
      const n = notes[i];
      let limit = state.span;
      for (const m of notes) {
        if (m.pitch === n.pitch && m.start > n.start && m.start < limit) limit = m.start;
      }
      const longest = limit - n.start;
      const length = Math.max(1, Math.min(longest, Math.round(rec.velocity)));
      notes[i] = { ...n, length };
    }
    const playhead = (((T * state.bpm) / 60) % state.span + state.span) % state.span;
    return { ...state, notes, playhead };
  },
  events: { in: { cell: 32, handle: 32 }, out: {} },
});
