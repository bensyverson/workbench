import { defineDialect } from "kit/define";

export const orbitsDialect = defineDialect({
  name: "orbits",
  // No lambdas: nothing a person writes runs later.
  state: { steps: "f64", beat: "f64" },
  text: (state) => `beat ${state.beat.toFixed(2)}`,
  ports: {
    out: {
      // One Event output for each distinct instrument input a marker names: play.<part>.<input>.
      play: { to: "instrument", note: "one record each time a marker that plays this input passes the top" },
    },
  },
});
