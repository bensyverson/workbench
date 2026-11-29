import { client } from "../client.grammar.js";

export default ($) => client("The usual")
  .program("curve", "plot")
  .start("running")
  .screen({ columns: [
    { rows: [{ editor: "curve" }, { problems: "curve" }], sizes: [3, 1] },
    { rows: [
      { view: "curve.graph" },
      { knob: "curve.zoom" },
      { transport: ["pause", "back"] },
    ], sizes: [8, 1, 1] },
  ] });
