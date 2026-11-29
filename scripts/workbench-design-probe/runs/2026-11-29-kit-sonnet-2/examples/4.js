import { client } from "../client.grammar.js";

// The two texts are placeholders: write them in the plot language.
export default ($) => client("Classroom")
  .program("teacher", "plot", { text: "y = x * x", fixed: true })
  .program("student", "plot", { text: "y = x" })
  .start("running")
  .screen({ rows: [
    { columns: [
      { rows: [{ heading: "Teacher" }, { editor: "teacher" }, { view: "teacher.graph" }] },
      { rows: [{ heading: "Yours" }, { editor: "student" }, { view: "student.graph" }] },
    ] },
    { problems: "student" },
    { columns: [
      { knob: ["teacher.zoom", "student.zoom"], label: "zoom" },
      { transport: ["slider"] },
      { reset: "student", label: "Reset" },
    ] },
  ], sizes: [6, 2, 1] });
