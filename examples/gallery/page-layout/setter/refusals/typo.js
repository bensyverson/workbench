import { setter } from "../setter.grammar.js";

export default ($) => setter("typo")
  .param("mesure", { value: 220, min: 60, max: 400 })
  .text("x");
