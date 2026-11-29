import { defineDialect } from "kit/define";

// The orbits Dialect has no lambdas, no state and no screen. Its one output is a
// `to` family: one Event output per instrument input that a marker plays.
export const orbitsDialect = defineDialect({
  name: "orbits",
  ports: {
    out: {
      plays: {
        to: "instrument",
        note: "One Event record each time a marker passes the top: the marker's values, as written, sent to the instrument input the marker names. The member is named '<instrument>.<input>'.",
      },
    },
  },
});
