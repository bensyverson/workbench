import { page, row, sized, show } from "../lang.grammar.js";

export default ($) => page("editor and picture")
  .panel("editor", { kind: "editor", title: "Code" })
  .panel("picture", { kind: "picture", title: "Preview" })
  .layout(row(
    sized(1, show("editor")),
    sized(1, show("picture")),
  ));
