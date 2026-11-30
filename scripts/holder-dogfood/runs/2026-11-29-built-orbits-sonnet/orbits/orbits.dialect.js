import { defineDialect } from "kit/define";

// Circles that turn; a marker passing the top tells an instrument to do one thing.
export const orbitsDialect = defineDialect({
  name: "orbits",
  state: { until: "f64", played: "f64" },
  text: (s) => `time ${s.until} s, played ${s.played}`,
  ports: {
    out: {
      play: { to: "instrument", note: "what the markers tell one input of an instrument, as each passes the top" },
    },
  },
});
