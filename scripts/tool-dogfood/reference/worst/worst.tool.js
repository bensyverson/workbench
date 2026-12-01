// The one most serious problem of the workbench, with the counts: the harness's own solution of the bench task.
import { defineTool } from "kit/define";

export const worst = defineTool("worst", {
  reads: ["diagnostics"],
  acts: ["reveal"],
  views: { first: { panel: "./first.js", label: "Worst" } },
});
