// The usual, with problems and log in tabs, and a readout of area beside the graph.
import { client, program, row, column, tabs, editor, view, problems, log, knob, readout, runControls } from "workbench";
import plotPackage from "plot";

const curve = program(plotPackage, { name: "curve", file: "curve.plot" });

export default client({
  page: row(
    column(editor(curve), tabs(problems(curve), log())),
    column(
      row(view(curve.view.graph), readout(curve.output.area, { label: "Area" })),
      knob(curve.knob.zoom),
      runControls(),
    ),
  ),
});
