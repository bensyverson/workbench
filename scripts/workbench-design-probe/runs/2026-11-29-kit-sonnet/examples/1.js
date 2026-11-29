import { client } from "../client.grammar.js";

export default ($) => client("usual")
  .program("curve", "plot", "curve.plot")
  .editor("code", "curve")
  .problems("errors", "curve")
  .view("graph", "curve.graph")
  .knob("zoom", "curve.zoom")
  .transport("clock", "pause", "back")
  .column("left", "code", "errors")
  .column("right", "graph", "zoom", "clock")
  .row("main", "left", "right")
  .page("main")
  .opens("running");
