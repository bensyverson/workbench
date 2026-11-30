import { defineDialect, exact } from "kit/define";

// A step sequencer that plays other languages' instruments: it holds them and runs none of them.
export const loopsDialect = defineDialect({
  name: "loops",
  numberType: "f64",
  text: (s) => `beat ${s.beat} played ${s.played}`,
  targets: { js: { accepts: "*", compare: exact() } },
  state: { beat: "f64", played: "f64" },
  ports: {
    out: { sends: { to: "instrument", note: "what the marks play on that input" } },
  },
});
