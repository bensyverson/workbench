import { client } from "../client.grammar.js";

export default ($) => client("usualAltered")
  .program("curve", "plot", "curve.plot")
  .editor("code", "curve")
  .problems("errors", "curve")
  .log("history")
  .view("graph", "curve.graph")
  .readout("area", "curve.area")
  .knob("zoom", "curve.zoom")
  .transport("clock", "pause", "back")
  .tabs("below", "errors", "history")
  .column("left", "code", "below")
  .row("result", "graph", "area")
  .column("right", "result", "zoom", "clock")
  .row("main", "left", "right")
  .page("main")
  .opens("running");
