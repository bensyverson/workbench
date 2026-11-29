import { screen } from "../lang.grammar.js";

export default ($) => screen("editor and picture")
  .panel("source", { kind: "editor", title: "Source" })
  .panel("preview", { kind: "picture", title: "Preview" })
  .layout({ row: [
    { panel: "source" },
    { panel: "preview" },
  ] });
