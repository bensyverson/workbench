// @ts-nocheck
import { defineUI, split } from "kit/define";
import { calc } from "./calc.grammar.js";
import { DEFAULT_GRAMMAR, DEFAULT_SOURCE } from "./defaults.js";

export const calcUI = defineUI(calc, {
  views: {
    ast: { panel: "./calc-ast.js", label: "Tree" },
    result: { panel: "./calc-result.js", label: "Result" },
  },
  layout: split("row", [1, 1], "controls", "ast"),
  controls: {
    source: { kind: "text", label: "Source", value: DEFAULT_SOURCE, lines: 6, max: 4000 },
    grammar: { kind: "text", label: "Grammar", value: DEFAULT_GRAMMAR, lines: 14, max: 6000 },
  },
});
