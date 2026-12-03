import { defineUI } from "kit/define";
import { glue } from "./glue.grammar.js";

// One panel: the computed number, large, and under it what it was computed from.
export const glueUI = defineUI(glue, {
  views: { readings: { panel: "./readings.panel.js", label: "Readings" } },
});
