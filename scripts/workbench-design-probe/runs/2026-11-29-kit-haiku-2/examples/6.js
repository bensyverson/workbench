import { page } from "../client.grammar.js";

// 6. My own: a classroom with two students and one teacher, one zoom knob for all three,
// the teacher's area read beside its graph, and the problems of both students together.
export default ($) => page("A classroom of two")
  .start("on open")
  .knob("zoom", { label: "Zoom" })
  .program("teacher", "plot")
    .text("(the teacher's starting text)")
    .editable(false)
    .bind("zoom", "zoom")
  .program("ann", "plot")
    .text("(Ann's starting text)")
    .editable(true)
    .reset(true)
    .bind("zoom", "zoom")
  .program("ben", "plot")
    .text("(Ben's starting text)")
    .editable(true)
    .reset(true)
    .bind("zoom", "zoom")
  .panel("teacherCode", { editor: ["teacher"] })
  .panel("teacherGraph", { view: "teacher" })
  .panel("teacherArea", { readout: { program: "teacher", output: "area" } })
  .panel("annCode", { editor: ["ann"] })
  .panel("annGraph", { view: "ann" })
  .panel("benCode", { editor: ["ben"] })
  .panel("benGraph", { view: "ben" })
  .panel("problems", { problems: ["ann", "ben"] })
  .panel("time", { time: "run" })
  .layout({
    column: [
      { row: [
        { column: [{ panel: "teacherCode" }, { panel: "teacherGraph" }, { panel: "teacherArea" }] },
        { column: [{ panel: "annCode" }, { panel: "annGraph" }] },
        { column: [{ panel: "benCode" }, { panel: "benGraph" }] },
      ] },
      { row: [{ knob: "zoom" }, { panel: "problems" }] },
      { panel: "time" },
    ],
  });
