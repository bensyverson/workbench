import { client } from "../client.grammar.js";

// Two students work from one teacher's text. The teacher's graph and its area readout sit
// across the top; each student has a text, its own problems and its own graph; one zoom
// knob and one time slider drive all three graphs.

export default ($) =>
  client("classroom-pair")
    .use("plot")
    .program("teacher", "plot")
      .text("y = x")
      .editable(false)
    .program("ana", "plot")
      .text("y = x + 1")
      .editable(true)
    .program("ben", "plot")
      .text("y = 2 * x")
      .editable(true)
    .knob("zoom", { min: 0.5, max: 5, value: 1 })
    .drive("zoom", ["teacher.zoom", "ana.zoom", "ben.zoom"])
    .transport("pause-and-scrub")
    .pane("teacher", { side: "top", arrange: "row", show: ["teacher.graph", "teacher.area"] })
    .pane("ana", { side: "left", arrange: "column", show: ["ana.editor", "ana.reset", "ana.problems", "ana.graph"] })
    .pane("ben", { side: "right", arrange: "column", show: ["ben.editor", "ben.reset", "ben.problems", "ben.graph"] })
    .pane("controls", { side: "bottom", arrange: "row", show: ["zoom", "transport"] });
