import { defineDialect, list, struct } from "kit/define";

// The run's state. A note has an id (0 to 127, lowest free when it is added), its pitch, the beat
// it starts on and its length in beats.
export const pianoroll = defineDialect({
  name: "pianoroll",
  state: {
    span: "f64",
    bpm: "f64",
    low: "f64",
    high: "f64",
    playhead: "f64",
    notes: list(struct({ id: "f64", pitch: "f64", start: "f64", length: "f64" }), 128),
  },
  ports: {
    in: {
      cell: {
        seam: "Event<{ index: f64, on: bool, velocity: f64 }>",
        note: "A grid cell clicked: index is its beat, velocity its pitch. A click on a cell with no note adds a one-beat note there; a click on a cell a note covers removes that note.",
      },
      handle: {
        seam: "Event<{ index: f64, on: bool, velocity: f64 }>",
        note: "A note's length handle dragged: index is the note's id, velocity its new length in beats. The note is resized, within the pattern and clear of the next note on its pitch.",
      },
    },
  },
  text(state) {
    return `pianoroll: ${state.span} beats, pitches ${state.low} to ${state.high}, ${state.bpm} bpm, ${state.notes.length} notes, playhead at beat ${state.playhead.toFixed(2)}`;
  },
});
