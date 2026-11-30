import { defineUI } from "kit/define";
import { face } from "./face.grammar.js";

export const faceUI = defineUI(face, { views: { specimen: { render: "./specimen.js", label: "Specimen" } } });
