// The usual: text and problems on the left, graph and controls on the right.
import { client, program, row, column, editor, view, problems, knob, runControls } from "workbench";
import plotPackage from "plot";

const curve = program(plotPackage, { name: "curve", file: "curve.plot" });

export default client({
  page: row(
    column(editor(curve), problems(curve)),
    column(view(curve.view.graph), knob(curve.knob.zoom), runControls()),
  ),
});
