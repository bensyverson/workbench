import { defineDialect, vector, list, struct } from "kit/define";

// MIDI note numbers: C4 is 60.
const NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
export const pitchName = (n) => NAMES[n % 12] + (Math.floor(n / 12) - 1);
export const pitchNumber = (text) => {
  const m = /^([A-G]#?)(-1|[0-9])$/.exec(text);
  if (!m || !NAMES.includes(m[1])) return null;
  const n = (Number(m[2]) + 1) * 12 + NAMES.indexOf(m[1]);
  return n <= 127 ? n : null;
};

export const pianorollDialect = defineDialect({
  name: "pianoroll",
  types: { v2: vector(2, "f64"), v3: vector(3, "f64") },
  state: {
    beats: "f64",
    tempo: "f64",
    group: "f64",
    playhead: "f64",
    rows: list(struct({ pitch: "f64", label: "str", sharp: "bool" }), 128),
    notes: list(struct({ pitch: "f64", start: "f64", length: "f64" })),
  },
  ports: {
    in: {
      cell: {
        seam: "Event<{ value: vec2 }>",
        note: "a click on the grid, [beat, MIDI pitch]: removes the note covering that cell, or adds a one-beat note there",
      },
      stretch: {
        seam: "Event<{ value: vec3 }>",
        note: "a drag of a note's end, [start beat of the note, its MIDI pitch, the beat the end is dragged to]",
      },
    },
  },
  text(state) {
    const lines = [`${state.beats} beats at ${state.tempo} bpm, playhead at beat ${state.playhead.toFixed(2)}`];
    for (const row of state.rows) {
      const here = state.notes.filter((n) => n.pitch === row.pitch).sort((a, b) => a.start - b.start);
      if (here.length === 0) continue;
      lines.push(`${row.label}: ${here.map((n) => `beat ${n.start} for ${n.length}`).join(", ")}`);
    }
    return lines.join("\n");
  },
});
