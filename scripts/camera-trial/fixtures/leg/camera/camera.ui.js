import { defineUI } from "kit/define";
import { camera } from "./camera.grammar.js";

// The reference camera's one view (a fixture, never a leg's input): the film as a grid of cells. The brightest cell,
// which the element scales by, is a read, so a test can ask for it; the element only maps cells to shades.
export const cameraUI = defineUI(camera, {
  views: {
    film: {
      element: "camera-film", module: "./camera-film.js", label: "Film",
      reads: { lit: (s) => s.reached > 0 },
    },
  },
});
