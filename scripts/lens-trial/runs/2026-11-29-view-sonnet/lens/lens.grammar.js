import { defineGrammar, name, data } from "kit/define";
import { lensDialect } from "./lens.dialect.js";
import { GLASSES } from "./glasses.js";

const glassNames = ["air", ...Object.keys(GLASSES)];

function checkSurface(call, ctx) {
  const s = call.args[0];
  if (s === null || typeof s !== "object") return;
  if (s.stop === true) {
    if (s.radius !== undefined) ctx.error("G001", "the stop is flat and takes no radius", { arg: 0, tip: "remove radius" });
    if (s.glass !== undefined) ctx.error("G002", "the stop sits in air and takes no glass", { arg: 0, tip: "remove glass" });
    return;
  }
  if (s.glass === undefined) ctx.error("G003", "a surface says what follows it", { arg: 0, tip: 'add glass: "air" or a glass code' });
  else if (!glassNames.includes(s.glass)) ctx.error("G004", "glass '" + s.glass + "' is not in the table", { arg: 0, tip: "use one of: " + glassNames.join(", ") });
  if (s.radius !== undefined && Math.abs(s.radius) <= s.semi) {
    ctx.error("G005", "a radius of " + s.radius + " mm cannot reach a semi-diameter of " + s.semi + " mm", { arg: 0, tip: "make |radius| larger than semi; leave radius out for a flat surface" });
  }
}

export const lens = defineGrammar(lensDialect, {
  root: "lens",
  params: { slot: "param" },
  constructs: {
    lens: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", "min?": "number", "max?": "number" })], as: "params" },
        format: { kind: "decl", args: [data({ width: data("number", { min: 1, max: 500 }), height: data("number", { min: 1, max: 500 }) })], once: true, required: true },
        surface: {
          kind: "decl",
          args: [data({
            "radius?": data("number", { min: -100000, max: 100000 }),
            "thickness?": data("number", { min: 0, max: 2000 }),
            "glass?": "string",
            semi: data("number", { min: 0.5, max: 500 }),
            "stop?": "boolean",
          })],
          required: true,
          check: checkSurface,
        },
      },
      check(record, ctx) {
        const surfaces = (record.surface ?? []).map((c) => (Array.isArray(c) ? c[0] : c));
        if (surfaces.length < 2 || surfaces.length > 40) ctx.error("G006", "a lens has 2 to 40 surfaces, the stop included");
        if (surfaces.filter((s) => s?.stop === true).length !== 1) ctx.error("G007", "a lens has exactly one stop", { tip: "add .surface({ stop: true, thickness: <mm>, semi: <mm> })" });
        surfaces.forEach((s, i) => {
          if (i < surfaces.length - 1 && s?.thickness === undefined) ctx.error("G008", "surface " + (i + 1) + " needs a thickness (only the last may leave it out)");
          if (s?.stop === true && i > 0 && surfaces[i - 1]?.glass !== "air") ctx.error("G009", "the stop follows a surface whose glass is air");
        });
        const end = surfaces[surfaces.length - 1];
        if (end && (end.stop === true || end.glass !== "air")) ctx.error("G010", "the last surface is a lens surface followed by air");
        const limits = { field: [0, 45], fnumber: [0.7, 64] };
        for (const [p, [lo, hi]] of Object.entries(limits)) {
          const d = record.params?.[p];
          if (!d || d.min === undefined || d.max === undefined || d.min < lo || d.max > hi) {
            ctx.error("G011", "declare the param '" + p + "' with min and max inside " + lo + " to " + hi, { tip: 'add .param("' + p + '", { value: <v>, min: <min>, max: <max> })' });
          }
        }
      },
    },
  },
});
