// Example 1: the usual. One plot program, one editor, graph, zoom, problems, transport.
// Program texts are illustrative; the real `plot` grammar is not given in the brief.
const CURVE = `k = 1
x from 0 to 6 step 0.05
y = sin(k * x)
area = integral(y)`;

export default page("Curve")
  .program("curve", "plot", CURVE)
  .editor("text", ["curve"])
  .show("graph", "curve", "graph")
  .knob("zoom", "curve.zoom")
  .problems("problems", ["curve"])
  .transport("transport")
  .layout(row(
    column("text", "problems"),
    column("graph", "zoom", "transport")
  ));
