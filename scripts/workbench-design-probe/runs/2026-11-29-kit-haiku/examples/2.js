import { client } from "../client.grammar.js";

// Fits in part. Left out: the problems and the log share one place, one shown at a time.
// Every pane is a flat list of views in one arrangement; a pane cannot hold a tabs group
// inside a column. So the log is not placed here, and the problems sit under the text.
// REFUSED: problems and log share one place, one shown at a time; a pane's arrangement cannot nest a tabs group under the text.

export default ($) =>
  client("usual-altered")
    .use("plot")
    .program("main", "plot")
      .text("y = x * 2")
      .editable(true)
    .transport("pause-and-scrub")
    .pane("code", { side: "left", arrange: "column", show: ["main.editor", "main.problems"] })
    .pane("graph", { side: "right", arrange: "row", show: ["main.graph", "main.area"] })
    .pane("controls", { side: "bottom", arrange: "row", show: ["transport"] });
