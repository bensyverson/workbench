import { defineGrammar, name, data } from "kit/define";
import { cameraDialect } from "./camera.dialect.js";

// Where a source is: its place on the axis is `distance` in front of the lens's first surface, at (x, y) from it.
const PLACE = {
  x: data("number", { min: -100000, max: 100000 }),
  y: data("number", { min: -100000, max: 100000 }),
  distance: data("number", { min: 1, max: 100000 }),
  wavelength: data("number", { min: 380, max: 780 }),
};

export const camera = defineGrammar(cameraDialect, {
  root: "camera",
  constructs: {
    camera: {
      opens: [name()],
      slots: {
        // A point light: shines equally in every direction.
        light: { kind: "decl", args: [data({ ...PLACE })] },
        // An evenly lit flat disc facing the lens: every point of it shines as a light does.
        disc: { kind: "decl", args: [data({ ...PLACE, radius: data("number", { min: 0.5, max: 10000 }) })] },
        // The film: its size, its grid of cells, and how far behind the lens's last surface it sits.
        film: {
          kind: "decl",
          args: [data({
            width: data("number", { min: 1, max: 500 }),
            height: data("number", { min: 1, max: 500 }),
            cols: data("number", { min: 1, max: 64, whole: true }),
            rows: data("number", { min: 1, max: 64, whole: true }),
            behind: data("number", { min: 0.1, max: 2000 }),
          })],
          once: true,
          required: true,
        },
      },
      check(record, ctx) {
        const sources = (record.light ?? []).length + (record.disc ?? []).length;
        if (sources === 0) ctx.error("F001", "a camera with no source photographs nothing", { tip: "add a .light(...) or a .disc(...)" });
      },
    },
  },
});
