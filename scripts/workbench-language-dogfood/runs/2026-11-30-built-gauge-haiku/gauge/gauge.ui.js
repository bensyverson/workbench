import { defineUI } from "kit/define";
import { gauge } from "./gauge.grammar.js";

export const gaugeUI = defineUI(gauge, {
  views: {
    panel: {
      render: "./gauge.view.js",
      label: "dials",
      frame: "panel",
      hits: "marked",
    },
  },
  controls: {
    limit: {
      kind: "number",
      label: "limit",
      min: 0,
      max: 100,
      value: 0,
      each: (record) =>
        Object.keys(record.dial).map((key) => ({
          key,
          label: key,
          value: record.dial[key].limit,
          min: record.dial[key].min,
          max: record.dial[key].max,
        })),
    },
  },
});
