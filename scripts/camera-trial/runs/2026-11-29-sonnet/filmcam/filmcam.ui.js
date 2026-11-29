import { defineUI } from "kit/define";
import { filmcam } from "./filmcam.grammar.js";

export const filmcamUI = defineUI(filmcam, {
  views: {
    photo: { element: "filmcam-photo", module: "./filmcam-photo.js", label: "Photograph" },
  },
});
