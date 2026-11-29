import { tone } from "tone";
import { screen, row, show, text } from "../lang.grammar.js";

export default ($) => {
  const lead = tone("lead").wave("sine").level(0.8);

  return screen("solo")
    .part(lead)
    .layout(row(
      show({ share: 2 }, lead.view.keys),
      text(lead)));
};
