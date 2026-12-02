import { defineUI, split, tabs } from "kit/define";
import { langplay } from "./langplay.grammar.js";

export const langplayUI = defineUI(langplay, {
  views: {
    bar: { render: "./bar.view.js", label: "Language and example" },
    grammar: { render: "./grammar.view.js", label: "Grammar" },
    source: { render: "./source.view.js", label: "Source" },
    map: { render: "./map.view.js", label: "Source map" },
    tree: { render: "./tree.view.js", label: "Syntax tree" },
    result: { render: "./result.view.js", label: "Result" },
    problems: { render: "./problems.view.js", label: "Errors" },
    rules: { render: "./rules.view.js", label: "Rules" },
    help: { render: "./help.view.js", label: "Help" },
  },
  controls: {
    source: { kind: "text", label: "Source", value: "", max: 2048, lines: 12 },
    grammar: { kind: "text", label: "Grammar", value: "", max: 4096, lines: 18 },
    pick: { kind: "record", label: "Language and example" },
    select: { kind: "record", label: "Selected tree node" },
    depth: { kind: "number", label: "Tree depth", min: 1, max: 24, step: 1, value: 24 },
    simplify: { kind: "toggle", label: "Fold chains", value: true },
  },
  actions: { export: { label: "Export grammar and source", module: "./export.js", export: "exportPlayground", gives: "file" } },
  layout: split("column", [2, 8],
    "bar",
    split("row", [1, 1],
      split("column", [4, 3, 3], "grammar", "source", "result"),
      split("column", [4, 3, 3], "tree", "map", tabs("problems", "rules", "help")))),
});
