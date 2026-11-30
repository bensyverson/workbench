import { gauge } from "./gauge.grammar.js";

export default ($) =>
  gauge("boiler")
    .dial("temp", { min: 0, max: 120, limit: 95 })
    .dial("pressure", { min: 0, max: 10, limit: 8 })
    .dial("flow", { min: 0, max: 50, limit: 40 });
