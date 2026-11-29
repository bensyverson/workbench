import { defineUI } from "kit/define";
import { camera } from "./camera.grammar.js";

// The photograph: the film's cells, drawn by the element in film-view.js. The state already holds each cell's
// colour, so the view needs no read.
export const cameraUI = defineUI(camera, {
  views: {
    photo: { element: "camera-photo", module: "./film-view.js", label: "Photograph", frame: "film" },
  },
});
