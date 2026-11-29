// 2. The usual, altered: problems and log share a place; area is read out beside the graph.
import { client, row, column, tabs, editor, problems, log, view, knob, readout, transport } from "workbench/client";

export default client("Plot")
  .program("curve", "plot", "./curve.plot")
  .page(
    row(
      column(
        editor().grow(3),
        tabs(problems(), log()),
      ),
      column(
        row(view("graph"), readout("area")),
        row(knob("zoom"), transport()),
      ),
    ),
  );
