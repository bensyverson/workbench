import { defineGrammar, name, data } from "kit/define";
import { cameraDialect } from "./camera.dialect.js";

// A camera is named. film(width, height, { cols, rows, behind }): the film's size in mm, its grid, and how far behind
// the lens's last surface it sits. light(x, y, distance, wavelength) is a point light; disc(x, y, distance, { radius,
// wavelength }) an evenly lit disc facing the lens. x is right and y up, in mm from the axis; distance is in front of
// the lens's first surface; a wavelength is in nanometers.
const mm = data("number", { min: -100000, max: 100000 });
const ahead = data("number", { min: 1, max: 1000000 });
const nm = data("number", { min: 380, max: 780 });

export const camera = defineGrammar(cameraDialect, {
  root: "camera",
  constructs: {
    camera: {
      opens: [name()],
      slots: {
        film: { kind: "decl", once: true, required: true, args: [data("number", { min: 1, max: 500 }), data("number", { min: 1, max: 500 }),
          data({ cols: data("number", { min: 1, max: 128 }), rows: data("number", { min: 1, max: 128 }), behind: data("number", { min: 0, max: 1000 }) })] },
        light: { kind: "decl", args: [mm, mm, ahead, nm] },
        disc: { kind: "decl", args: [mm, mm, ahead, data({ radius: data("number", { min: 0.001, max: 100000 }), wavelength: nm })] },
      },
      check(record, ctx) {
        const f = record.film;
        if (f && f[2].cols * f[2].rows > 4096) ctx.error("E001", `a film of ${f[2].cols} by ${f[2].rows} cells is over 4096 cells`);
      },
    },
  },
});
