// Example 2: the usual, altered. Problems and log share a tab area;
// a readout of `area` sits beside the graph.
const CURVE = `k = 1
x from 0 to 6 step 0.05
y = sin(k * x)
area = integral(y)`;

export default page("Curve")
  .program("curve", "plot", CURVE)
  .editor("text", ["curve"])
  .show("graph", "curve", "graph")
  .readout("area", "curve.area", {label: "Area"})
  .knob("zoom", "curve.zoom")
  .problems("problems", ["curve"])
  .log("log")
  .transport("transport")
  .layout(row(
    column("text", tabs("problems", "log")),
    column(row("graph", "area"), "zoom", "transport")
  ));
