import { gauge } from "./gauge.grammar.js";

export default () => gauge("engine")
  .dial("rpm", { min: 0, max: 8000, limit: 6500 })
  .dial("temperature", { min: -20, max: 140, limit: 105 })
  .dial("pressure", { min: 0, max: 10, limit: 7 });
