import { defineGrammar, data, name } from "kit/define";
import { gaugeDialect } from "./gauge.dialect.js";

const MAX_DIALS = 8;

// A gauge Program: a panel name and its dials. Each dial is declared once, by name.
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
        },
      },
      check(record, ctx) {
        const dials = record.dial ?? {};
        const names = Object.keys(dials);
        if (names.length > MAX_DIALS) {
          ctx.error("G001", `a panel takes at most ${MAX_DIALS} dials, this one has ${names.length}`, {
            tip: `remove dials until there are ${MAX_DIALS} or fewer`,
          });
        }
        for (const n of names) {
          const d = dials[n];
          if (!(d.min < d.max)) {
            ctx.error("G002", `dial '${n}': min ${d.min} must be below max ${d.max}`, {
              at: { slot: "dial", name: n },
              tip: "give the dial a range with min below max",
            });
          } else if (d.limit < d.min || d.limit > d.max) {
            ctx.error("G003", `dial '${n}': limit ${d.limit} is outside its range ${d.min} to ${d.max}`, {
              at: { slot: "dial", name: n },
              tip: "give the limit a value between min and max, the ends included",
            });
          }
        }
      },
    },
  },
});
