const teacher = program("teacher", "plot", {
  text: `y = x * x - 2
area = integral(y, 0, 2)`,
  editable: false,
});
const student = program("student", "plot", {
  text: `y = x + 1
area = integral(y, 0, 2)`,
});

const zoom = link("zoom", teacher.knob("zoom"), student.knob("zoom"));

page(
  column(
    row(
      column(editor(teacher), teacher.view("graph")),
      column(editor(student), student.view("graph"), problems(student)),
    ),
    row(zoom, button("Reset my text", reset(student))),
    transport(),
  ),
  { title: "Compare with the teacher" },
);
