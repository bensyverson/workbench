import { scene } from "../scene.grammar.js";

export default () => scene("stage")
  .room({ eye: 1.2, backdrop: 18 })
  .shape("ball", { kind: "ball", x: 0, y: 1, z: 3, size: 0.5, color: "red" });
