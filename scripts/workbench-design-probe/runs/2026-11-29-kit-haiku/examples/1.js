import { client } from "../client.grammar.js";

export default ($) =>
  client("usual")
    .use("plot")
    .program("main", "plot")
      .text("y = x * 2")
      .editable(true)
    .transport("pause-and-scrub")
    .pane("code", { side: "left", arrange: "column", show: ["main.editor", "main.problems"] })
    .pane("graph", { side: "right", arrange: "column", show: ["main.graph", "main.zoom"] })
    .pane("controls", { side: "bottom", arrange: "row", show: ["transport"] });
