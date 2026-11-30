import { gauge } from "./gauge.grammar.js";

export default () => gauge("boiler")
  .dial("temperature", { min: 0, max: 120, limit: 90 })
  .dial("pressure", { min: 0, max: 10, limit: 7.5 })
  .dial("flow", { min: 0, max: 50, limit: 40 });
