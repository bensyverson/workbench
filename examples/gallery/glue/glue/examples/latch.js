import { glue } from "../glue.grammar.js";

// Remembers a level: a record over the threshold lowers it, the next one at or under raises it back.
export default ($) => glue("latch")
  .param("threshold", { value: 10, min: 0, max: 100 })
  .label("level")
  .memory("level", 8)
  .event("seen", "level", (r) => r.value > $.threshold ? 4 : 8)
  .give((m) => m.level);
