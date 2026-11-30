import { defineDialect, exact } from "kit/define";

// A drum machine: it counts the hits it was sent and offers its signal.
export const drumsDialect = defineDialect({
  name: "drums",
  numberType: "f64",
  text: (s) => `hits ${s.hits} audio ${s.audio}`,
  targets: { js: { accepts: "*", compare: exact() } },
  state: { hits: "f64", audio: "f64" },
  ports: {
    in: { hit: { seam: "Event<{ drum: 'kick' | 'snare' | 'hat' }>", note: "a drum to strike" } },
    out: { audio: { seam: "f64", from: "audio", note: "the signal now" } },
  },
});
