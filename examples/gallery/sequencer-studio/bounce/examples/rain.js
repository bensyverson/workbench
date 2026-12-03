import { bounce } from "../bounce.grammar.js";

export default ($) => bounce("rain")
  .param("gravity", { value: 90, min: 0, max: 250 })
  .param("bounce", { value: 1, min: 0.6, max: 1 })
  .ball("a", { kind: "circle", at: [20, 20], vel: [18, 0], size: 4, pitch: 60 })
  .ball("b", { kind: "square", at: [70, 40], vel: [-25, 0], size: 4, pitch: 67 })
  .peg("mid", { at: [50, 70], size: 6, pitch: 76 });
