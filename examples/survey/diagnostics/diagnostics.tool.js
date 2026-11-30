// What is wrong with the workbench, as a view a workbench file places: a tool, so no Dialect and no run.
import { defineTool } from "kit/define";

export const diagnostics = defineTool("diagnostics", {
  reads: ["diagnostics"],
  acts: ["reveal"],
  views: { problems: { panel: "./list.js", label: "Diagnostics" } },
});
