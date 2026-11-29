import { page, row, column, tabs, sized, show } from "../lang.grammar.js";

export default ($) => page("editor and picture, with problems, log and dial")
  .panel("editor", { kind: "editor", title: "Code" })
  .panel("picture", { kind: "picture", title: "Preview" })
  .panel("problems", { kind: "problems", title: "Problems" })
  .panel("log", { kind: "log", title: "Log" })
  .panel("dial", { kind: "dial", title: "Speed" })
  .layout(row(
    sized(1, column(
      sized(2, show("editor")),
      sized(1, tabs(
        sized(1, show("problems")),
        sized(1, show("log")),
      )),
    )),
    sized(1, column(
      sized(2, show("picture")),
      sized(1, show("dial")),
    )),
  ));
