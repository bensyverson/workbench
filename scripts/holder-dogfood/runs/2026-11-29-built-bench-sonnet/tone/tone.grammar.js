import { defineGrammar, name, data } from "kit/define";
import { toneDialect } from "./tone.dialect.js";

// tone("<name>").wave("<sine | saw>")
export const tone = defineGrammar(toneDialect, {
  root: "tone",
  constructs: { tone: { opens: [name()], slots: {
    wave: { kind: "decl", args: [data("string")], once: true, check(call, ctx) {
      if (call.args[0] !== "sine" && call.args[0] !== "saw") ctx.error("T001", `a wave is "sine" or "saw", not "${call.args[0]}"`, { arg: 0 });
    } },
  } } },
});
