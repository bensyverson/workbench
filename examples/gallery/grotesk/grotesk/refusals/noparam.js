import { face } from "../grotesk.grammar.js";

// Refused: a face declares fifteen params, and this one declares one.
export default ($) => face("noparam")
  .param("xHeight", { value: 500, min: 300, max: 700 })
  .kern([]);
