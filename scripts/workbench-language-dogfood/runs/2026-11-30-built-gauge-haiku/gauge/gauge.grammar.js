import { defineGrammar, data, name } from "kit/define";
import { gaugeDialect } from "./gauge.dialect.js";

export const gauge = defineGrammar(gaugeDialect, {
  root: "panel",
  constructs: {
    panel: {
      opens: [name()],
      slots: {
        dial: {
          kind: "decl",
          args: [name("dial"), data({ min: "number", max: "number", limit: "number" })],
          required: true,
          check(call, ctx) {
            const range = call.args[1];
            const dial = call.args[0];
            if (!(range.max > range.min)) {
              ctx.error("G001", `dial '${dial}' has max ${range.max}, which is not above its min ${range.min}`, {
                arg: 1,
                tip: "write the range as { min, max } with max above min",
              });
            } else if (range.limit < range.min || range.limit > range.max) {
              ctx.error("G001", `dial '${dial}' has limit ${range.limit}, outside its range ${range.min}..${range.max}`, {
                arg: 1,
                tip: "write a limit between min and max, both ends included",
              });
            }
          },
        },
      },
      check(record, ctx) {
        const count = Object.keys(record.dial).length;
        if (count > 16) {
          ctx.error("G002", `a gauge panel has at most 16 dials, this one has ${count}`, {
            tip: "keep at most 16 dial(...) calls in one panel",
          });
        }
      },
    },
  },
});
