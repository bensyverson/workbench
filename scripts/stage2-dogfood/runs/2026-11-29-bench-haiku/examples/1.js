import { tone } from "tone";
import { screen } from "../lang.grammar.js";

export default ($) => {
  const lead = tone("lead").wave("saw").level(0.5);
  return screen("keys-only")
    .hold(lead)
    .arrange({ row: [
      { share: 1, of: lead.view.keys },
      { share: 1, of: "text" },
    ] });
};
