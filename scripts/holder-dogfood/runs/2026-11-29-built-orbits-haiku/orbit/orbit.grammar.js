import { defineGrammar, name, data, ref, handle, program, recordOf, oneOf, seamProblem } from "kit/define";
import { orbitDialect } from "./orbit.dialect.js";

// orbit("<name>")
//   .instrument(<part>)                                  an instrument Program, of any language that takes events
//   .orbit("<name>", { radius: <n>, period: <beats> })   a circle
//   .marker("<orbit>", <angle>, <part>.in.<input>, { <field>: <value> })   a marker, and what it plays
export const orbit = defineGrammar(orbitDialect, {
  root: "orbit",
  constructs: {
    orbit: {
      opens: [name()],
      slots: {
        instrument: { kind: "decl", args: [program("inst")], required: true },
        orbit: { kind: "decl", args: [name("ring"), data({ radius: "number", period: data("number", { above: 0 }) })] },
        marker: {
          kind: "decl",
          args: [
            ref("ring"),
            data("number", { min: 0, below: 360 }),
            handle("in", { of: "inst", kind: "event" }),
            data(recordOf(oneOf("number", "string", "boolean"))),
          ],
          check(call, ctx) {
            const h = call.args[2];
            const why = seamProblem(ctx.programs[h.part].in[h.name], call.args[3]);
            if (why) ctx.error("O002", why, { arg: 3 });
          },
        },
      },
      check(record, ctx) {
        const used = new Set((record.marker ?? []).map((m) => m[0]));
        for (const ring of Object.keys(record.orbit ?? {})) {
          if (!used.has(ring)) ctx.error("O003", `orbit "${ring}" has no marker, so it plays nothing`, { tip: `add a .marker("${ring}", <angle>, <part>.in.<input>, { … }), or remove the orbit` });
        }
      },
    },
  },
});
