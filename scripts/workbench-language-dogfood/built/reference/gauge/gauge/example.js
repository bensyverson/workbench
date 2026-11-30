import { gauge } from "./gauge.grammar.js";

export default ($) => gauge("engine")
  .dial("heat", { min: 0, max: 100, limit: 80 })
  .dial("load", { min: 0, max: 100, limit: 60 })
  .dial("wear", { min: 0, max: 100, limit: 40 });
