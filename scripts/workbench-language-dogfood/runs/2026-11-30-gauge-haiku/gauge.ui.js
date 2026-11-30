import { defineUI } from "kit/define";
import { gauge } from "./gauge.grammar.js";

export const gaugeUI = defineUI(gauge, {
  views: {
    dials: {
      render: "./gauge.view.js",
      label: "Dials",
      frame: "panel",
      // The panel's own default: only marked elements (the limit markers) take the pointer,
      // so a view stacked over it still reaches the markers.
      hits: "marked",
    },
  },

  // One keyed number Control, one instance per dial: a person sets a dial's limit by key.
  // The declaration's min, max and value are the fallback; each dial's entry gives its own.
  controls: {
    setLimit: {
      kind: "number",
      label: "Limit",
      min: 0,
      max: 1,
      value: 0,
      each: (record) =>
        Object.keys(record.dial ?? {}).map((key) => {
          const d = record.dial[key];
          return { key, label: `${key} limit`, min: d.min, max: d.max, value: d.limit };
        }),
    },
  },
});
