import { defineDialect, exact, list, struct } from "kit/define";

// A step sequencer (a trial fixture): a Program lists its steps, and the run plays one each beat, round and round.
export const keysDialect = defineDialect({
  name: "keys",
  numberType: "f64",
  text: (s) => `beat ${s.beat}, step ${s.at}`,
  spaces: {},
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  state: { beat: "f64", at: "f64", steps: list(struct({ key: "f64", velocity: "f64" }), 16) },
  frames: {},
  ports: {
    in: {},
    out: { played: { seam: "Event<{ key: f64, velocity: f64 }>", note: "the step just played: its key in semitones and its velocity from 0 to 1" } },
  },
});
