import { defineGrammar, name, data } from "kit/define";
import { faceDialect } from "./face.dialect.js";

// face("<name>").family("<family>").cut({ weight: <100 to 900>, slant: <true | false> }), one .cut per weight it has
export const face = defineGrammar(faceDialect, {
  root: "face",
  constructs: { face: { opens: [name()], slots: {
    family: { kind: "decl", args: [data("string")], once: true, required: true },
    cut: { kind: "decl", args: [data({ weight: "number", slant: "boolean" })], check(call, ctx) {
      const w = call.args[0].weight;
      if (w < 100 || w > 900) ctx.error("F001", `a weight is from 100 to 900, not ${w}`, { arg: 0 });
    } },
  } } },
});
