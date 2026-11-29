// A classroom page: the teacher's curve (locked) beside the student's.
import { client, program, row, column, panel, editor, view, problems, knob, resetTextButton, runControls, timeSlider } from "workbench";
import plotPackage from "plot";

const teacher = program(plotPackage, { name: "teacher", file: "teacher.plot" });
const student = program(plotPackage, { name: "student", file: "student.plot" });

export default client({
  page: column(
    row(
      panel("Teacher",
        editor(teacher, { readOnly: true }),
        view(teacher.view.graph),
      ),
      panel("Your curve",
        editor(student),
        view(student.view.graph),
      ),
    ),
    problems(student),
    row(
      knob([teacher.knob.zoom, student.knob.zoom], { label: "Zoom" }),
      resetTextButton(student, { label: "Reset" }),
    ),
    row(runControls(), timeSlider()),
  ),
});
