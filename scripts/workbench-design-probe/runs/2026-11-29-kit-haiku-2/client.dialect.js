import { defineDialect } from "kit/define";

// What each package declares, as the task describes them. A package is a finished
// file written by someone else; the client names it, and these are the names it may use.
// Ports map name -> kind ("value" or "event"). Each package has exactly one view, named by its package.
export const PACKAGES = {
  plot: {
    knobs: ["zoom"],
    inputs: {},
    outputs: { area: "value" },
  },
  voice: {
    knobs: ["cutoff", "depth"],
    inputs: { note: "event" },
    outputs: { signal: "value" },
  },
  keys: {
    knobs: [],
    inputs: {},
    outputs: { played: "event" },
  },
  mixer: {
    knobs: ["level"],
    inputs: { a: "value", b: "value", c: "value" },
    outputs: { mix: "value" },
  },
};

// A client language has no lambdas and no run of its own: it only says what a page holds.
export const clientLang = defineDialect({ name: "client" });
