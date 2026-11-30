import { defineUI, split } from "kit/define";
import { gauge } from "./gauge.grammar.js";

export const gaugeUI = defineUI(gauge, {
  views: {
    panel: { render: "./panel.js", label: "Panel", frame: "panel", hits: "marked" },
  },
  layout: split("column", [3, 1], "panel", "controls"),
  controls: {
    limit: {
      kind: "number", label: "Limit", min: 0, max: 1, value: 0,   // each dial's own replace these
      each: (record) => Object.entries(record.dial).map(([key, d]) =>
        ({ key, label: `${key} limit`, min: d.min, max: d.max, value: d.limit })),
    },
  },
});
