import { defineGrammar, name, data, enumOf } from "kit/define";
import { lensbenchDialect } from "./lensbench.dialect.js";
import { GLASSES } from "./glasses.js";

export const lens = defineGrammar(lensbenchDialect, {
  root: "lens",
  constructs: {
    lens: {
      opens: [name()],
      slots: {
        field: { kind: "decl", once: true, required: true, args: [data("number", { min: 0, max: 30 })] },
        aperture: { kind: "decl", once: true, required: true, args: [data("number", { min: 1, max: 22 })] },
        film: {
          kind: "decl", once: true, required: true,
          args: [data({ width: data("number", { min: 1, max: 300 }), height: data("number", { min: 1, max: 300 }) })],
        },
        surface: {
          kind: "decl", required: true,
          args: [data({
            "radius?": data("number", { min: -2000, max: 2000 }),
            "thickness?": data("number", { min: 0, max: 500 }),
            "glass?": enumOf(Object.keys(GLASSES)),
            semiDiameter: data("number", { min: 0.5, max: 200 }),
            "stop?": "boolean",
          })],
        },
      },
      check(record, ctx) {
        const surfaces = record.surface ?? [];
        if (surfaces.length < 2 || surfaces.length > 62)
          ctx.error("E001", `a lens takes 2 to 62 surfaces, not ${surfaces.length}`, { tip: "add .surface({ ... }) calls from the object side to the image side" });
        const stops = surfaces.filter((s) => s.stop === true).length;
        if (stops !== 1)
          ctx.error("E002", `a lens has exactly one aperture stop, not ${stops}`, { tip: "mark one surface with stop: true" });
        surfaces.forEach((s, i) => {
          if (i < surfaces.length - 1 && s.thickness === undefined)
            ctx.error("E003", `surface ${i + 1} has no thickness`, { tip: "give the distance to the next surface; only the last surface leaves it out" });
        });
        const last = surfaces[surfaces.length - 1];
        if (last !== undefined && (last.glass !== undefined || last.thickness !== undefined))
          ctx.error("E004", "the last surface leaves out glass and thickness", { tip: "air follows it, and the image plane sits at the paraxial focus" });
      },
    },
  },
});
