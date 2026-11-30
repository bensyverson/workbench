import { gauge } from "./gauge.grammar.js";

// One boiler panel with three dials.
export default ($) =>
  gauge("boiler")
    .dial("temp", { min: 0, max: 120, limit: 90 })
    .dial("pressure", { min: 0, max: 10, limit: 8 })
    .dial("flow", { min: 0, max: 50, limit: 40 });
