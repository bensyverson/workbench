import { page } from "../client.grammar.js";

// 2. The usual, altered: the problems and the log share a place, one shown at a time;
// beside the graph, a readout of area's latest value.
export default ($) => page("The usual, altered")
  .start("on open")
  .knob("zoom", { label: "Zoom" })
  .program("main", "plot")
    .text("(starting text of the plot program)")
    .editable(true)
    .bind("zoom", "zoom")
  .panel("code", { editor: ["main"] })
  .panel("problems", { problems: ["main"] })
  .panel("log", { log: "run" })
  .panel("graph", { view: "main" })
  .panel("area", { readout: { program: "main", output: "area" } })
  .panel("time", { time: "run" })
  .layout({
    column: [
      { row: [
        { column: [{ panel: "code" }, { tabs: [{ panel: "problems" }, { panel: "log" }] }] },
        { column: [{ panel: "graph" }, { knob: "zoom" }] },
        { panel: "area" },
      ] },
      { panel: "time" },
    ],
  });
