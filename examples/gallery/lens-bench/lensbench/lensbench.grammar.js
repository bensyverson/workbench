import { defineGrammar, data, name } from "kit/define";
import { lensbench } from "./lensbench.dialect.js";
import { geometryProblems } from "./optics/geometry.js";

const PARAMS = ["sensor", "fnumber", "objdist"];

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
        for (const p of PARAMS) {
          if (record.params?.[p] === undefined) ctx.error("E106", `the lens declares no param '${p}'`, { tip: `write .param("${p}", { value, min, max }); a lens declares ${PARAMS.join(", ")} (sensor diagonal in mm, working f-number, object distance in mm with 1000000 standing for infinity)` });
        }
        if (s.length < 2) ctx.error("E100", "a lens needs at least two surfaces", { tip: "add .surface({ radius, t, glass, size }) calls, object side first" });
        if (s.length > 20) ctx.error("E105", `a lens has at most 20 surfaces, this one has ${s.length}`, { tip: "remove surfaces" });
        let stops = 0;
        s.forEach((x, i) => {
          if (x.stop) {
            stops++;
            if (x.radius !== 0) ctx.error("E107", `surface ${i + 1}: the stop must be flat`, { tip: "write radius: 0 on the surface with stop: true", at: { slot: "surface", index: i } });
          }
          if (!/^([0-9]{6}|air)$/.test(x.glass)) ctx.error("E101", `surface ${i + 1}: '${x.glass}' is not a six-digit glass code or "air"`, { tip: "a glass code is nd - 1 to three places, then vd times ten: 517642 is a BK7 crown", at: { slot: "surface", index: i } });
          if (i < s.length - 1 && x.t === undefined) ctx.error("E102", `surface ${i + 1} has no thickness t`, { tip: "every surface but the last says the distance to the next", at: { slot: "surface", index: i } });
        });
        if (stops !== 1) ctx.error("E103", `a lens has exactly one stop, this one has ${stops}`, { tip: "write stop: true on one flat surface" });
        if (s.length > 0 && s[s.length - 1].glass !== "air") ctx.error("E104", "the last surface must leave into air", { tip: 'write glass: "air" on the last surface' });
        for (const p of geometryProblems(s)) ctx.warn("E110", p.message, { tip: "change a radius, a thickness or a semi-diameter so the surfaces stay apart", at: { slot: "surface", index: p.index } });
      },
    },
  },
});
