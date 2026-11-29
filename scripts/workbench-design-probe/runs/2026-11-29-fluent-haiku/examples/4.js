// Example 4: classroom. Teacher's program is read-only; student's is editable.
// One zoom knob and one time slider drive both graphs.
const TEACHER = `x from 0 to 6 step 0.05
y = sin(x)`;

const STUDENT = `x from 0 to 6 step 0.05
y = sin(2 * x)`;

export default page("Lesson")
  .program("teacher", "plot", TEACHER, {editable: false})
  .program("student", "plot", STUDENT)
  .editor("teacher-text", ["teacher"])
  .editor("student-text", ["student"])
  .show("teacher-graph", "teacher", "graph")
  .show("student-graph", "student", "graph")
  .knob("zoom", ["teacher.zoom", "student.zoom"], {label: "Zoom"})
  .time("time")
  .problems("problems", ["student"])
  .reset("reset", "student")
  .layout(column(
    row(
      column("teacher-text", "teacher-graph"),
      column("student-text", "problems", "student-graph")
    ),
    "zoom",
    "time",
    "reset"
  ));
