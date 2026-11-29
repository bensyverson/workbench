// 4. A classroom page: the teacher's curve (fixed) beside the student's (editable).
import { client, row, column, editor, problems, view, knob, timeline, button } from "workbench/client";

export default client("Curves: lesson 3")
  .program("teacher", "plot", "./teacher.plot")
  .program("student", "plot", "./student.plot")
  .page(
    column(
      row(
        column(
          editor().of("teacher").readOnly(),
          view("graph").of("teacher"),
        ),
        column(
          editor().of("student"),
          view("graph").of("student"),
        ),
      ).grow(4),
      problems().of("student"),
      row(
        knob("zoom").of("teacher", "student"),
        timeline(),
        button("Reset").restoresText().of("student"),
      ),
    ),
  );
