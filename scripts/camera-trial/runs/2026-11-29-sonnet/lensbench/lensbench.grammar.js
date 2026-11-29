import { defineGrammar, name, data } from "kit/define";
import { lensbenchDialect } from "./lensbench.dialect.js";
import { GLASSES } from "./glasses.js";

export const lensbench = defineGrammar(lensbenchDialect, {
  root: "lens",
  params: { slot: "param" },
  constructs: {
    lens: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", "min?": "number", "max?": "number" })], as: "params" },
        // The imaging area: width and height in mm.
        image: { kind: "decl", args: [data("number", { min: 1, max: 500 }), data("number", { min: 1, max: 500 })], once: true, required: true },
        // One surface, object side first. Radius in mm, 0 = flat. thickness: to the next surface.
        // glass: what fills that space (left out: air).
        surface: {
          kind: "decl",
          args: [data("number", { min: -5000, max: 5000 }), data({
            "thickness?": data("number", { min: 0, max: 1000 }),
            "glass?": "string",
            semi: data("number", { min: 0.5, max: 500 }),
            "stop?": "boolean",
          })],
          check(call, ctx) {
            const [radius, o] = call.args;
            if (o.glass !== undefined && !Object.hasOwn(GLASSES, o.glass)) {
              ctx.error("E001", `glass '${o.glass}' is not in the table`, { arg: 1, tip: `use one of: ${Object.keys(GLASSES).join(", ")}; leave glass out for air` });
            }
            if (radius !== 0 && Math.abs(radius) < o.semi) {
              ctx.error("E002", `a radius of ${radius} cannot be ${o.semi} high: the semi-diameter passes the sphere`, { arg: 0, tip: "make |radius| at least semi, or write 0 for a flat surface" });
            }
          },
        },
      },
      check(record, ctx) {
        const s = record.surface ?? [];
        if (s.length < 2 || s.length > 24) ctx.error("E003", `a lens takes 2 to 24 surfaces, not ${s.length}`);
        const stops = s.filter(([, o]) => o?.stop === true).length;
        if (stops !== 1) ctx.error("E004", `a lens takes exactly one stop, not ${stops}`, { tip: "add stop: true to one surface" });
        s.forEach(([, o], i) => {
          if (i < s.length - 1 && o?.thickness === undefined) ctx.error("E005", `surface ${i + 1} has no thickness to the next surface`);
        });
        if (s.length && s[s.length - 1][1]?.glass !== undefined) ctx.error("E006", "the last surface ends the lens, so the space after it is air");
        for (const p of ["field", "fnumber"]) {
          if (!record.params?.[p]) ctx.error("E007", `the lens declares no param '${p}'`, { tip: `add .param("${p}", { value, min, max })` });
        }
      },
    },
  },
});
