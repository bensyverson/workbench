import { client } from "../client.grammar.js";

export default ($) => client("The usual, altered")
  .program("curve", "plot")
  .start("running")
  .screen({ columns: [
    { rows: [{ editor: "curve" }, { tabs: [{ problems: "curve" }, { log: true }] }], sizes: [3, 1] },
    { rows: [
      { columns: [{ view: "curve.graph" }, { readout: "curve.area", label: "area" }], sizes: [4, 1] },
      { knob: "curve.zoom" },
      { transport: ["pause", "back"] },
    ], sizes: [8, 1, 1] },
  ] });
