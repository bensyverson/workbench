import { setter } from "../setter.grammar.js";

export default ($) => setter("note")
  .param("measure", { value: 220, min: 60, max: 400 })
  .param("height", { value: 120, min: 60, max: 500 })
  .param("size", { value: 10, min: 6, max: 36 })
  .param("margin", { value: 20, min: 0, max: 60 })
  .param("indent", { value: 12, min: 0, max: 48 })
  .param("gap", { value: 0, min: 0, max: 2 })
  .param("align", { value: "left", options: ["left", "justify", "center", "right"] })
  .param("breaks", { value: "firstfit", options: ["firstfit", "balanced"] })
  .param("keep", { value: true })
  .text("Gone to the market. The key is under the blue pot.\nFeed the cat before noon.");
