import { defineUI, split } from "kit/define";
import { langplay } from "./langplay.grammar.js";
import { START_SOURCE, START_GRAMMAR } from "./defaults.js";

export const langplayUI = defineUI(langplay, {
  views: {
    editors: { render: "./editors.view.js", label: "Source and grammar" },
    tree: { panel: "./tree.view.js", label: "Syntax tree" },
    result: { panel: "./result.view.js", label: "Result" },
    problems: { panel: "./problems.view.js", label: "Errors" },
  },
  controls: {
    source: { kind: "text", label: "Source", value: START_SOURCE, max: 2000, lines: 30 },
    grammar: { kind: "text", label: "Grammar", value: START_GRAMMAR, max: 4096, lines: 30 },
  },
  layout: split("row", [1, 1], "editors", split("column", [2, 1, 1], "tree", "result", "problems")),
});
