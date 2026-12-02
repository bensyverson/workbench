import { site } from "../site.grammar.js";

// Two probes, each declared by name. Alone nothing stands them anywhere, so the samples lie where they are.
export default ($) => site("ground")
  .param("reach", { value: 6, min: 2, max: 20 })
  .size({ width: 160, height: 100 })
  .probe("north")
  .probe("south")
  .sample({ at: [40, 30], worth: 5 })
  .sample({ at: [130, 80], worth: 3 });
