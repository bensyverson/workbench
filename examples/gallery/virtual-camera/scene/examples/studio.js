import { scene } from "../scene.grammar.js";

export default () => scene("stage")
  .room({ eye: 0.5, backdrop: 12 })
  .shape("card", { kind: "card", x: -0.17, y: 0.42, z: 0.95, size: 0.15, color: "#4fd1ff" })
  .shape("ball", { kind: "ball", x: 0.06, y: 0.45, z: 1.5, size: 0.28, color: "#ff6a3d" })
  .shape("cone", { kind: "cone", x: 0.52, y: 0.3, z: 2.4, size: 0.6, color: "#7ddf64" })
  .shape("board", { kind: "card", x: -0.75, y: 0.6, z: 3.8, size: 0.6, color: "#f2d16b" })
  .shape("lampA", { kind: "lamp", x: 0.55, y: 1.3, z: 6.5, size: 0.07, color: "#ffd9a0" })
  .shape("lampB", { kind: "lamp", x: -0.35, y: 1.2, z: 7, size: 0.07, color: "#a0c8ff" })
  .shape("lampC", { kind: "lamp", x: 1.3, y: 0.95, z: 7.5, size: 0.08, color: "#ff90c0" });
