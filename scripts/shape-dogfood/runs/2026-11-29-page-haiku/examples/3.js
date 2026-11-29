import { page, row, column, tabs, sized, show } from "../lang.grammar.js";

// Four arrangements deep on the path to the log: row > column > tabs > row.
export default ($) => page("every kind, four arrangements deep")
  .panel("editor", { kind: "editor", title: "Code" })
  .panel("picture", { kind: "picture", title: "Preview" })
  .panel("problems", { kind: "problems", title: "Problems" })
  .panel("log", { kind: "log", title: "Log" })
  .panel("dial", { kind: "dial", title: "Speed" })
  .layout(row(
    sized(3, column(
      sized(2, show("editor")),
      sized(1, tabs(
        sized(1, row(
          sized(1, show("problems")),
          sized(1, show("log")),
        )),
        sized(1, show("picture")),
      )),
    )),
    sized(1, show("dial")),
  ));
