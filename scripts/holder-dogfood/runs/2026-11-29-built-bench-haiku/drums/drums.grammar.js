import { defineGrammar, name, data } from "kit/define";
import { drumsDialect } from "./drums.dialect.js";

// drums("<name>").pad("<kick | snare | hat>", { decay: <seconds> })
export const drums = defineGrammar(drumsDialect, {
  root: "drums",
  constructs: { drums: { opens: [name()], slots: {
    pad: { kind: "decl", args: [data("string"), data({ decay: "number" })], check(call, ctx) {
      if (!["kick", "snare", "hat"].includes(call.args[0])) ctx.error("D100", `a pad is "kick", "snare" or "hat", not "${call.args[0]}"`, { arg: 0 });
    } },
  } } },
});
