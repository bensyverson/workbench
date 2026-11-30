import { defineUI, split } from "kit/define";
import { gauge } from "./gauge.grammar.js";

export const gaugeUI = defineUI(gauge, {
  views: {
    panel: { render: "./gauge.view.js", label: "Gauges", frame: "panel" },
  },
  controls: {
    // One number control per dial; each entry's range and value replace the ones here.
    limit: {
      kind: "number",
      label: "Limit",
      min: 0,
      max: 1,
      value: 0,
      each: (record) => Object.entries(record.dial).map(([key, d]) => (
        { key, label: `${key} limit`, min: d.min, max: d.max, value: d.limit }
      )),
    },
  },
  layout: split("column", [3, 1], "panel", "controls"),
});
