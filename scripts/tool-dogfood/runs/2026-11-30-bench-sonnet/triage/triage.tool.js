import { defineTool } from "kit/define";

export const triage = defineTool("triage", {
  reads: ["diagnostics"],
  acts: ["reveal"],
  views: { worst: { panel: "./worst.js", label: "Worst problem" } },
});
