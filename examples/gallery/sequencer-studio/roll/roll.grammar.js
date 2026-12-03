import { defineGrammar, name, data } from "kit/define";
import { rollDialect } from "./roll.dialect.js";

export const roll = defineGrammar(rollDialect, {
  root: "roll",
  params: { slot: "param" },
  constructs: {
    roll: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("params"), data({ value: "number", "min?": "number", "max?": "number" })], as: "params" },
        track: { kind: "decl", args: [name("track"), data({ label: "string", hue: data("number", { min: 0, max: 360 }) })] },
        range: { kind: "decl", args: [data({ low: data("number", { min: 24, max: 96, whole: true }), high: data("number", { min: 36, max: 108, whole: true }) })], once: true, required: true },
      },
      check(record, ctx) {
        if (!(record.params && "seconds" in record.params)) ctx.error("R001", "a roll declares the param 'seconds'", { tip: `add .param("seconds", { value: <v>, min: <min>, max: <max> })` });
        if (record.range && record.range.high - record.range.low < 12) ctx.error("R002", "the range must span at least an octave", { at: { slot: "range" } });
      },
    },
  },
});
