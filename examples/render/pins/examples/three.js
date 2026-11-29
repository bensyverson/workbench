import { pins } from "../pins.grammar.js";

// Three pins: drag one's handle to move it, and the Program's text follows.
export default ($) => pins("board")
  .param("tilt", { value: 0, min: -40, max: 40 })
  .pin({ at: [40, 30] })
  .pin({ at: [150, 20] })
  .pin({ at: [120, 75] });
