import { client } from "../client.grammar.js";

// 1. The usual: text on the left, graph on the right.
export default ($) => client("usual")
  .uses("plot", { views: ["graph"], knobs: ["zoom"], outputs: { area: "value" } })
  .program("curve", "plot", { text: "y = sin(x)" })
  .editor("text", "curve")
  .problems("problems", "curve")
  .knob("zoom", "curve.zoom")
  .transport("time", "pause", "back")
  .view("graph", "curve.graph")
  .column("left", "text", "problems", "zoom", "time")
  .weight("text", 4)
  .row("main", "left", "graph")
  .page("main");
