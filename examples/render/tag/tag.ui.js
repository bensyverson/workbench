import { defineUI } from "kit/define";
import { tag } from "./tag.grammar.js";

// One render view in the tag's own frame: a workbench stacks it over another part's view.
export const tagUI = defineUI(tag, {
  views: { plate: { render: "./tag-plate.js", label: "Plate", frame: "c" } },
});
