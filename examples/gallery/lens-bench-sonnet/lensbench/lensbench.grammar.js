import { defineGrammar, data, name } from "kit/define";
import { lensbench } from "./lensbench.dialect.js";

export const lens = defineGrammar(lensbench, {
  root: "lens",
  params: { slot: "param" },
  constructs: {
    lens: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", "min?": "number", "max?": "number" })], as: "params" },
        surface: {
          kind: "decl",
          args: [data({
            radius: data("number", { min: -5000, max: 5000 }),
            "t?": data("number", { min: 0, max: 500 }),
            glass: "string",
            size: data("number", { above: 0, max: 200 }),
            "stop?": "boolean",
          })],
        },
      },
      check(record, ctx) {
        const s = record.surface;
        if (s.length < 2) ctx.error("L100", "a lens needs at least two surfaces", { tip: "add .surface({ radius, t, glass, size }) calls, object side first" });
        let stops = 0;
        s.forEach((x, i) => {
          if (x.stop) stops++;
          if (!/^([0-9]{6}|air)$/.test(x.glass)) ctx.error("L101", `surface ${i + 1}: '${x.glass}' is not a six-digit glass code or "air"`, { at: { slot: "surface", index: i } });
          if (i < s.length - 1 && x.t === undefined) ctx.error("L102", `surface ${i + 1} has no thickness t`, { tip: "every surface but the last says the distance to the next", at: { slot: "surface", index: i } });
        });
        if (stops !== 1) ctx.error("L103", `a lens has exactly one stop, this one has ${stops}`, { tip: "write stop: true on one flat surface" });
        if (s.length > 0 && s[s.length - 1].glass !== "air") ctx.error("L104", "the last surface must leave into air", { tip: 'write glass: "air" on the last surface' });
      },
    },
  },
});
