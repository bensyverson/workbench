import { client } from "../client.grammar.js";

// 4. A classroom page: the teacher's curve beside the student's.
export default ($) => client("classroom")
  .uses("plot", { views: ["graph"], knobs: ["zoom"], outputs: { area: "value" } })
  .program("teacher", "plot", { text: "y = x * x", locked: true })
  .program("student", "plot", { text: "y = x" })

  .editor("teacherText", "teacher")
  .view("teacherGraph", "teacher.graph")
  .column("teacherSide", "teacherText", "teacherGraph")
  .editor("studentText", "student")
  .view("studentGraph", "student.graph")
  .column("studentSide", "studentText", "studentGraph")
  .row("sides", "teacherSide", "studentSide")

  .knob("zoom", "teacher.zoom", "student.zoom")
  .transport("time", "slider")
  .reset("startOver", "student")
  .row("bar", "zoom", "time", "startOver")
  .weight("time", 3)
  .problems("problems", "student")

  .column("main", "sides", "bar", "problems")
  .weight("sides", 6)
  .page("main");
