import { page } from "../lang.grammar.js";

export default ($) => page("body page")
  .flow("body")
  .flow("sidebar")
  .layout({ share: 1, across: [
    { share: 1, flow: "body" },
    { share: 1, down: [
      { share: 3, continues: "body" },
      { share: 1, flow: "sidebar" },
    ] },
  ] });
