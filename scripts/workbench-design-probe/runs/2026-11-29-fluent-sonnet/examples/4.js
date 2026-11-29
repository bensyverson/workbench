import { client, ui } from "workbench";

export default client("Curves in class")
  .program("teacher", "plot", "teacher.js")
  .program("student", "plot", "student.js")
  .page(
    ui.row(
      ui.column(
        ui.editor("teacher").readOnly().title("Teacher"),
        ui.view("teacher.graph"),
      ),
      ui.column(
        ui.editor("student").title("You"),
        ui.view("student.graph"),
      ),
    ).share(4),
    ui.problems("student"),
    ui.knob("teacher.zoom", "student.zoom"),
    ui.timeline(),
    ui.row(
      ui.transport(),
      ui.resetText("student").title("Reset my text"),
    ),
  );
