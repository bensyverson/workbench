import { defineGrammar, name, data } from "kit/define";
import { gaugeDialect } from "./gauge.dialect.js";

const MOST = 8;

export const gauge = defineGrammar(gaugeDialect, {
  root: "gauge",
  constructs: {
    gauge: {
      opens: [name()],
      slots: {
        dial: {
          kind: "decl",
          args: [name("dial"), data({ min: "number", max: "number", limit: "number" })],
          required: true,
          check(call, ctx) {
            const { min, max, limit } = call.args[1];
            if (!(max > min)) ctx.error("G001", `a dial's max (${max}) must be above its min (${min})`, { arg: 1, tip: "give min below max" });
            else if (limit < min || limit > max) ctx.error("G002", `the limit ${limit} is outside the dial's range ${min} to ${max}`, { arg: 1, tip: "give a limit from min to max" });
          },
        },
      },
      check(record, ctx) {
        for (const extra of Object.keys(record.dial ?? {}).slice(MOST))
          ctx.error("G003", `a panel holds at most ${MOST} dials`, { at: { slot: "dial", name: extra }, tip: "split the dials over two panels" });
      },
    },
  },
});
