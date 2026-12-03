import { setter } from "../setter.grammar.js";

export default ($) => setter("narrow")
  .param("measure", { value: 66, min: 40, max: 200 })
  .param("height", { value: 40, min: 20, max: 200 })
  .param("size", { value: 10, min: 6, max: 18 })
  .param("margin", { value: 8, min: 0, max: 20 })
  .param("indent", { value: 0, min: 0, max: 20 })
  .param("gap", { value: 0, min: 0, max: 1 })
  .param("align", { value: "justify", options: ["left", "justify", "center", "right"] })
  .param("breaks", { value: "balanced", options: ["firstfit", "balanced"] })
  .param("keep", { value: false })
  .text("An incomprehensibility fits nowhere.");
