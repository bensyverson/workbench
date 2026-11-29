import { page } from "../client.grammar.js";

// 1. The usual: one plot program, its text on the left with the problems under it,
// the graph on the right, the zoom knob and the run controls.
export default ($) => page("The usual")
  .start("on open")
  .knob("zoom", { label: "Zoom" })
  .program("main", "plot")
    .text("(starting text of the plot program)")
    .editable(true)
    .bind("zoom", "zoom")
  .panel("code", { editor: ["main"] })
  .panel("problems", { problems: ["main"] })
  .panel("graph", { view: "main" })
  .panel("time", { time: "run" })
  .layout({
    column: [
      { row: [
        { column: [{ panel: "code" }, { panel: "problems" }] },
        { column: [{ panel: "graph" }, { knob: "zoom" }] },
      ] },
      { panel: "time" },
    ],
  });
