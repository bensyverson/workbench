import { defineDialect, exact } from "kit/define";

// A one-voice synth: it holds the last note and bend it was sent and offers its signal.
export const toneDialect = defineDialect({
  name: "tone",
  numberType: "f64",
  text: (s) => `pitch ${s.pitch} level ${s.level} notes ${s.notes} audio ${s.audio}`,
  targets: { js: { accepts: "*", compare: exact() } },
  state: { pitch: "f64", level: "f64", notes: "f64", audio: "f64" },
  inputs: { object: "In", name: "inp" },
  objects: { In: { label: "the inputs (inp)", members: {} } },
  globals: { inp: "In" },
  ports: {
    in: {
      note: { seam: "Event<{ pitch: f64, velocity: f64 = 1 }>", note: "a note to sound" },
      bend: { seam: "f64", default: 0, note: "how far the pitch is bent, in semitones" },
    },
    out: { audio: { seam: "f64", from: "audio", note: "the signal now" } },
  },
});
