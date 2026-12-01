import { defineTool } from "kit/define";

// Shows the studio's worst problem and how many errors and warnings it has, from the workbench's own check.
export const problems = defineTool("problems", {
  reads: ["diagnostics"],
  acts: ["reveal"],
  views: { worst: { panel: "./problems.js", label: "Problems" } },
});
