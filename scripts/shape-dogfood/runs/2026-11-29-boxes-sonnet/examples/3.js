import { page } from "../lang.grammar.js";

export default ($) => page("notes page")
  .style("text", { margin: 12, leading: 14 })
  .style("small", { margin: 6, leading: 10 })
  .flow("header")
  .flow("body")
  .flow("sidebar")
  .flow("footnotes")
  .layout({ share: 1, down: [
    { share: 1, style: "text", flow: "header" },
    { share: 8, style: "text", across: [
      { share: 2, flow: "body" },
      { share: 3, down: [
        { share: 2, continues: "body" },
        { share: 1, across: [
          { share: 2, continues: "body" },
          { share: 1, style: "small", flow: "sidebar" },
        ] },
      ] },
    ] },
    { share: 1, style: "small", flow: "footnotes" },
  ] });
