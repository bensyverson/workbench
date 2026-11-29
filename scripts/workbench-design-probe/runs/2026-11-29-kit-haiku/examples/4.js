import { client } from "../client.grammar.js";

export default ($) =>
  client("classroom")
    .use("plot")
    .program("teacher", "plot")
      .text("y = x")
      .editable(false)
    .program("student", "plot")
      .text("y = x + 1")
      .editable(true)
    .knob("zoom", { min: 0.5, max: 5, value: 1 })
    .drive("zoom", ["teacher.zoom", "student.zoom"])
    .transport("pause-and-scrub")
    .pane("teacher", { side: "left", arrange: "column", show: ["teacher.editor", "teacher.graph"] })
    .pane("student", { side: "right", arrange: "column", show: ["student.editor", "student.reset", "student.problems", "student.graph"] })
    .pane("controls", { side: "bottom", arrange: "row", show: ["zoom", "transport"] });
