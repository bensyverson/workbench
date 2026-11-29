import { client, ui } from "workbench";

export default client("Curve plotter")
  .program("curve", "plot")
  .autoplay()
  .page(
    ui.row(
      ui.column(
        ui.editor("curve").share(3),
        ui.tabs(
          ui.problems(),
          ui.log(),
        ),
      ),
      ui.column(
        ui.row(
          ui.view("curve.graph"),
          ui.value("curve.area"),
        ),
        ui.knob("curve.zoom"),
        ui.transport(),
      ),
    ),
  );
