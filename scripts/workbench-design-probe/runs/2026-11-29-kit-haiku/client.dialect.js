import { defineDialect, exact } from "kit/define";

// The packages a client may name, and what each declares (task.md, "Packages").
// Event kinds: "event" for a stream of records, "value" for a value read on every step.
// Knob ranges are NOT in task.md; the numbers here are guesses, see REPORT.md.
export const PACKAGES = {
  plot: {
    inputs: {},
    outputs: { area: "value" },
    knobs: { zoom: { min: 0.1, max: 10 } },
    views: ["graph"],
  },
  voice: {
    inputs: { note: "event" },
    outputs: { signal: "value" },
    knobs: { cutoff: { min: 20, max: 8000 }, depth: { min: 0, max: 1 } },
    views: ["face"],
  },
  keys: {
    inputs: {},
    outputs: { played: "event" },
    knobs: {},
    views: ["grid"],
  },
  mixer: {
    inputs: { a: "value", b: "value", c: "value" },
    outputs: { mix: "value" },
    knobs: { level: { min: 0, max: 1 } },
    views: ["meter"],
  },
};

// Views the client may place for any program, whatever its package.
// "reset" is allowed only on an editable program.
export const GENERATED = ["editor", "problems", "log", "reset"];

export const clientDialect = defineDialect({
  name: "client",
  numberType: "f64",
  spaces: { page: { pure: true } },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  text() {
    return "";
  },
});
