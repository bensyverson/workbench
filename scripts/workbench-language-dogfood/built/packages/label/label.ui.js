import { defineUI } from "kit/define";
import { label } from "./label.grammar.js";

export const labelUI = defineUI(label, { views: { caption: { render: "./caption.js", frame: "card", label: "Caption" } } });
