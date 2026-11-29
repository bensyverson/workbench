import { client } from "../client.grammar.js";

// 2. The usual, altered: problems and log share a place; area is read out beside the graph.
export default ($) => client("usualAltered")
  .uses("plot", { views: ["graph"], knobs: ["zoom"], outputs: { area: "value" } })
  .program("curve", "plot", { text: "y = sin(x)" })
  .editor("text", "curve")
  .problems("problems", "curve")
  .log("log")
  .tabs("notes", "problems", "log")
  .knob("zoom", "curve.zoom")
  .transport("time", "pause", "back")
  .view("graph", "curve.graph")
  .readout("area", "curve.area")
  .column("left", "text", "notes", "zoom", "time")
  .weight("text", 4)
  .row("right", "graph", "area")
  .weight("graph", 5)
  .row("main", "left", "right")
  .page("main");
