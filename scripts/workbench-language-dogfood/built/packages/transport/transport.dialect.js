import { defineDialect, exact } from "kit/define";

// The beat of a bar and its playhead.
export const transportDialect = defineDialect({
  name: "transport",
  numberType: "f64",
  text: (s) => `beat ${s.beat} tempo ${s.tempo}`,
  targets: { js: { accepts: "*", compare: exact() } },
  // elapsed: beats run since the start; target: the argument a drag of the playhead writes
  state: { beat: "f64", tempo: "f64", elapsed: "f64", target: "str" },
  frames: { bar: { dims: 2, note: "x in beats from the bar's first beat, y from 0 at the top to 1 at the bottom", extent: (record) => ({ min: [0, 0], max: [record.bar.beats, 1] }) } },
  ports: {
    in: { tempo: { seam: "Event<{ value: f64 }>", note: "a new tempo, in beats per minute" } },
    out: { beat: { seam: "f64", from: "beat", note: "the beat the playhead is on" } },
  },
});
