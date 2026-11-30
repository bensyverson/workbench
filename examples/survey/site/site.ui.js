import { defineUI } from "kit/define";
import { site } from "./site.grammar.js";

// One render view in the site's own frame (site-ground.js): the ground and its samples. It has a frame, so a workbench can
// stack other packages' views over it. How many samples are left is a read, so a test can ask for it.
export const siteUI = defineUI(site, {
  views: {
    ground: { render: "./site-ground.js", label: "Ground", frame: "m", reads: { left: (s) => s.left } },
  },
});
