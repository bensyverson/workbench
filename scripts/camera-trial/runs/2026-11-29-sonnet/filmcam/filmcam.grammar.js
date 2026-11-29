import { defineGrammar, name, data } from "kit/define";
import { filmcamDialect } from "./filmcam.dialect.js";

const place = {
  x: data("number", { min: -100000, max: 100000 }),
  y: data("number", { min: -100000, max: 100000 }),
  distance: data("number", { min: 1, max: 1000000 }),
  wavelength: data("number", { min: 380, max: 780 }),
  "power?": data("number", { min: 0, max: 1000000 }),
};

export const filmcam = defineGrammar(filmcamDialect, {
  root: "camera",
  constructs: {
    camera: {
      opens: [name()],
      slots: {
        // The film: size in mm, cells across and down, and its distance behind the lens's last surface.
        film: {
          kind: "decl",
          args: [data({
            width: data("number", { min: 1, max: 500 }),
            height: data("number", { min: 1, max: 500 }),
            cols: data("number", { min: 1, max: 96, whole: true }),
            rows: data("number", { min: 1, max: 64, whole: true }),
            behind: data("number", { min: 0.1, max: 5000 }),
          })],
          once: true,
          required: true,
        },
        // A point light. x right, y up from the axis; distance in front of the first surface; mm and nm.
        light: { kind: "decl", args: [name("source"), data(place)] },
        // An evenly lit disc facing the lens. power is the whole disc's.
        disc: { kind: "decl", args: [name("source"), data({ ...place, radius: data("number", { min: 0.001, max: 100000 }) })] },
      },
      check(record, ctx) {
        const count = Object.keys(record.light ?? {}).length + Object.keys(record.disc ?? {}).length;
        if (count < 1 || count > 12) ctx.error("E001", `a scene takes 1 to 12 sources, not ${count}`, { tip: "add .light(\"<name>\", { x, y, distance, wavelength })" });
      },
    },
  },
});
