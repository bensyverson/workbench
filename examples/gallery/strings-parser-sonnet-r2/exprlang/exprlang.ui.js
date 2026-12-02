// @ts-nocheck
import { defineUI, split } from "kit/define";
import { exprlang } from "./exprlang.grammar.js";
import { DEFAULT_SOURCE } from "./defaults.js";

export const exprUI = defineUI(exprlang, {
  views: { result: { panel: "./result.js", label: "Result" } },
  layout: split("row", [1, 1], "controls", "result"),
  controls: {
    source: { kind: "text", label: "Source", value: DEFAULT_SOURCE, lines: 8, max: 4000 },
  },
});
