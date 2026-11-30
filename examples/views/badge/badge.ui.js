import { defineUI } from "kit/define";
import { badge } from "./badge.grammar.js";

// One web view in the badge's own frame: a workbench stacks it over another part's view. Whether the badge is "loud" is a
// read, so a test can ask for it; the element only colors by it.
export const badgeUI = defineUI(badge, {
  views: {
    label: {
      element: "badge-label", module: "./badge-label.js", label: "Badge", frame: "c",
      reads: { shown: (s) => s.n, loud: (s) => s.n >= 3 },
    },
  },
});
