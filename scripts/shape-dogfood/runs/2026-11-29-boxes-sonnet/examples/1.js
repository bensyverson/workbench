import { page } from "../lang.grammar.js";

export default ($) => page("title page")
  .flow("body")
  .layout({ share: 1, flow: "body" });
