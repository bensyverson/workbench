import { defineUI } from "kit/define";
import { layout } from "./layout.grammar.js";

export const layoutUI = defineUI(layout, { views: { pages: { render: "./pages.js", frame: "sheet", label: "Pages" } } });
