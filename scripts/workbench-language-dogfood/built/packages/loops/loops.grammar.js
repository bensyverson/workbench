import { defineGrammar, name, ref, data, program, handle, recordOf, oneOf, seamProblem } from "kit/define";
import { loopsDialect } from "./loops.dialect.js";

// loops("<name>").plays(<instrument>).ring("<ring>", { beats: <n> }).mark("<ring>", <instrument>.in.<input>, { <values> }, { at: <beat> })
export const loops = defineGrammar(loopsDialect, {
  root: "loops",
  constructs: { loops: { opens: [name()], slots: {
    plays: { kind: "decl", args: [program("instrument")] },
    ring: { kind: "decl", args: [name("ring"), data({ beats: "number" })], check(call, ctx) {
      const { beats } = call.args[1];
      if (!Number.isInteger(beats) || beats < 1) ctx.error("R001", `a ring has a whole number of beats, 1 or more, not ${beats}`, { arg: 1 });
    } },
    mark: { kind: "decl", args: [
      ref("ring"),
      handle("in", { of: "instrument", kind: "event" }),
      data(recordOf(oneOf("number", "string", "boolean"))),
      data({ at: data("number", { min: 0, max: 63, whole: true }) }),
    ], check(call, ctx) {
      const h = call.args[1];
      const why = seamProblem(ctx.programs[h.part].in[h.name], call.args[2]);
      if (why) ctx.error("R002", `${h.part}.in.${h.name} does not take that: ${why}`, { arg: 2 });
    } },
  } } },
});
