import { defineDialect, list, struct, exact } from "kit/define";

// The checker's reference piano roll (fixtures only, never a leg's input): notes on a grid of beats by pitches, a
// playhead the runtime advances, and a window of 16 beats that scrolls.

export const rollDialect = defineDialect({
  name: "roll",
  numberType: "f64",
  text: (s) => `head ${s.head}`,
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} } },
  globals: { $: "Params" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  environment() { return { objects: { Params: { members: {} } } }; },
  state: {
    head: "f64", scroll: "f64",
    notes: list(struct({ pitch: "f64", start: "f64", length: "f64", at: "str" }), 64),
  },
  frames: { grid: { dims: 2, note: "x in beats from the window's first, y in rows from the top", extent: () => ({ min: [0, 0], max: [16, 12] }) } },
  ports: {
    in: {
      cell: { seam: "Event<{ value: vec2 }>", note: "the cell clicked: [beat, row]", delivery: { keepLast: 8 } },
      scroll: { seam: "Event<{ value: f64 }>", note: "the first beat shown", delivery: { keepLast: 4 } },
    },
    out: { head: { seam: "f64", from: "head", note: "the playhead's beat" } },
  },
});
