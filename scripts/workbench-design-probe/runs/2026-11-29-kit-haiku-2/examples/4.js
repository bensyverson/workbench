import { page } from "../client.grammar.js";

// 4. A classroom page: the teacher's plot (fixed) and the student's plot (editable),
// side by side; one zoom knob for both; one time slider for both; problems of the student only.
export default ($) => page("A classroom")
  .start("on open")
  .knob("zoom", { label: "Zoom" })
  .program("teacher", "plot")
    .text("(the teacher's starting text)")
    .editable(false)
    .bind("zoom", "zoom")
  .program("student", "plot")
    .text("(the student's starting text)")
    .editable(true)
    .reset(true)
    .bind("zoom", "zoom")
  .panel("teacherCode", { editor: ["teacher"] })
  .panel("teacherGraph", { view: "teacher" })
  .panel("studentCode", { editor: ["student"] })
  .panel("studentGraph", { view: "student" })
  .panel("problems", { problems: ["student"] })
  .panel("time", { time: "run" })
  .layout({
    column: [
      { row: [
        { column: [{ panel: "teacherCode" }, { panel: "teacherGraph" }] },
        { column: [{ panel: "studentCode" }, { panel: "studentGraph" }] },
      ] },
      { row: [{ knob: "zoom" }, { panel: "problems" }] },
      { panel: "time" },
    ],
  });
