import { screen } from "../lang.grammar.js";

export default ($) => screen("workbench")
  .panel("source", { kind: "editor", title: "Source" })
  .panel("preview", { kind: "picture", title: "Preview" })
  .panel("issues", { kind: "problems", title: "Problems" })
  .panel("output", { kind: "log", title: "Log" })
  .panel("speed", { kind: "dial", title: "Speed" })
  .layout({ row: [
    { column: [
      { panel: "source", share: 3 },
      { tabs: [
        { panel: "issues" },
        { panel: "output" },
      ] },
    ] },
    { column: [
      { panel: "preview", share: 3 },
      { panel: "speed" },
    ] },
  ] });
