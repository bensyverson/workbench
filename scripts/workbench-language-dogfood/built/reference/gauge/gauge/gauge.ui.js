import { defineUI } from "kit/define";
import { gauge } from "./gauge.grammar.js";

export const gaugeUI = defineUI(gauge, {
  views: { dials: { render: "./dials.js", frame: "panel", label: "Dials" } },
  controls: { limit: { kind: "number", label: "Limit", min: 0, max: 100, value: 50, each: (record) => Object.entries(record.dial).map(([key, d]) => ({ key, label: key, value: d.limit })) } },
});
