// 1. The usual: one plot program, text left, graph right.
import { client, row, column, editor, problems, view, knob, transport } from "workbench/client";

export default client("Plot")
  .program("curve", "plot", "./curve.plot")
  .page(
    row(
      column(
        editor().grow(3),
        problems(),
      ),
      column(
        view("graph"),
        row(knob("zoom"), transport()),
      ),
    ),
  );
