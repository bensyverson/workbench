import { site } from "../site.grammar.js";

// Four samples placed by hand. Alone, nothing probes the site, so they lie where they are.
export default ($) => site("ground")
  .param("reach", { value: 6, min: 2, max: 20 })
  .size({ width: 160, height: 100 })
  .sample({ at: [40, 30], worth: 5 })
  .sample({ at: [70, 50], worth: 2 })
  .sample({ at: [120, 20], worth: 8 })
  .sample({ at: [130, 80], worth: 3 });
