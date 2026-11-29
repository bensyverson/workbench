import { client, ui } from "workbench";

export default client("Curve plotter")
  .program("curve", "plot")
  .autoplay()
  .page(
    ui.row(
      ui.column(
        ui.editor("curve").share(3),
        ui.problems(),
      ),
      ui.column(
        ui.view("curve.graph"),
        ui.knob("curve.zoom"),
        ui.transport(),
      ),
    ),
  );
