import { screen } from "../lang.grammar.js";

export default ($) => screen("studio")
  .panel("main", { kind: "editor", title: "Main file" })
  .panel("helpers", { kind: "editor", title: "Helpers" })
  .panel("preview", { kind: "picture", title: "Preview" })
  .panel("reference", { kind: "picture", title: "Reference" })
  .panel("issues", { kind: "problems", title: "Problems" })
  .panel("output", { kind: "log", title: "Log" })
  .panel("speed", { kind: "dial", title: "Speed" })
  .panel("gain", { kind: "dial", title: "Gain" })
  .layout({ row: [
    { share: 2, column: [
      { share: 3, row: [
        { share: 2, tabs: [
          { panel: "main" },
          { panel: "helpers" },
        ] },
        { column: [
          { panel: "reference" },
          { row: [
            { panel: "speed" },
            { panel: "gain" },
          ] },
        ] },
      ] },
      { tabs: [
        { panel: "issues" },
        { panel: "output" },
      ] },
    ] },
    { panel: "preview" },
  ] });
