import { defineGrammar, name, data, enumOf, listOf } from "kit/define";
import { bounceDialect } from "./bounce.dialect.js";

const point = listOf(data("number", { min: 6, max: 94 }), { min: 2 });
const speed = listOf(data("number", { min: -150, max: 150 }), { min: 2 });
const note = data("number", { min: 36, max: 96, whole: true });
const radius = data("number", { min: 2, max: 8 });

export const bounce = defineGrammar(bounceDialect, {
  root: "room",
  params: { slot: "param" },
  constructs: {
    room: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("params"), data({ value: "number", "min?": "number", "max?": "number" })], as: "params" },
        ball: { kind: "decl", args: [name("ball"), data({ kind: enumOf(["circle", "square", "triangle"]), at: point, vel: speed, size: radius, pitch: note })] },
        peg: { kind: "decl", args: [name("peg"), data({ at: point, size: radius, pitch: note })] },
      },
      check(record, ctx) {
        for (const p of ["gravity", "bounce"]) {
          if (!(record.params && p in record.params)) ctx.error("E001", `a room declares the param '${p}'`, { tip: `add .param("${p}", { value: <v>, min: <min>, max: <max> })` });
        }
        if (Object.keys(record.ball ?? {}).length > 16) ctx.error("E002", "a room declares at most 16 shapes", {});
      },
    },
  },
});
