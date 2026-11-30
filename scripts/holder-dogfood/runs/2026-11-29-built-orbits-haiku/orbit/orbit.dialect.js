import { defineDialect } from "kit/define";

// An orbit language: circles that turn, with markers on them. A marker plays one
// thing on one instrument as it passes the top. Each instrument input a marker
// names gets one Event output, in the `plays` family.
export const orbitDialect = defineDialect({
  name: "orbit",
  state: { at: "f64", plays: "f64" },
  text: (s) => `at ${s.at} s, played ${s.plays} times`,
  ports: {
    out: {
      plays: { to: "inst", note: "what a marker plays, one output per instrument input a marker names" },
    },
  },
});
