import { client } from "../client.grammar.js";

export default ($) => client("classroom")
  .program("teacher", "plot", "teacher.plot", "locked")
  .program("student", "plot", "student.plot")

  .editor("teacherCode", "teacher")
  .editor("studentCode", "student")
  .view("teacherGraph", "teacher.graph")
  .view("studentGraph", "student.graph")
  .knob("zoom", "teacher.zoom", "student.zoom")
  .transport("time", "time", "pause")
  .problems("errors", "student")
  .revert("reset", "student")

  .column("theirs", "teacherCode", "teacherGraph")
  .column("mine", "studentCode", "studentGraph")
  .title("theirs", "Teacher")
  .title("mine", "Your work")
  .row("pair", "theirs", "mine")
  .row("controls", "zoom", "time", "reset")
  .column("main", "pair", "errors", "controls")
  .page("main")
  .opens("running");
