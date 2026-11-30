import { defineGrammar, name, data } from "kit/define";
import { gaugeDialect } from "./gauge.dialect.js";

export const gauge = defineGrammar(gaugeDialect, {
  root: "panel",
  constructs: {
    panel: {
      opens: [name()],
      slots: {
        // .dial("<name>", { min, max, limit })
        dial: {
          kind: "decl",
          args: [name("dial"), data({ min: "number", max: "number", limit: "number" })],
          required: true,
          check(call, ctx) {
            const { min, max, limit } = call.args[1];
            if (Object.keys(ctx.program.dial).length > 8)
              ctx.error("G001", "A panel holds at most 8 dials.", { arg: 0, tip: "Split the dials over two panels." });
            if (!(min < max))
              ctx.error("G002", `min (${min}) must be below max (${max}).`, { arg: 1, tip: "Write the range's low end as min and its high end as max." });
            else if (limit < min || limit > max)
              ctx.error("G003", `limit (${limit}) is outside the range ${min} to ${max}.`, { arg: 1, tip: "Give a limit from min to max, or widen the range." });
          },
        },
      },
    },
  },
});
