import { filmcam } from "../filmcam.grammar.js";

export default () => filmcam("empty-scene")
  .film({ width: 36, height: 24, cols: 48, rows: 32, behind: 50 });
