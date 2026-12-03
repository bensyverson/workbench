import { defineGrammar, name, data, ref, listOf } from "kit/define";
import { typefaceDialect } from "./typeface.dialect.js";

export const typeface = defineGrammar(typefaceDialect, {
  root: "typeface",
  shapes: {
    run: { chars: "string", width: data("number", { min: 0, max: 2000 }) },
    metricsOfFace: {
      family: "string",
      line: data("number", { min: 500, max: 3000 }),
      ascent: data("number", { min: 200, max: 1500 }),
      fallback: data("number", { min: 0, max: 2000 }),
      widths: listOf("run"),
    },
  },
  constructs: {
    typeface: {
      opens: [name()],
      slots: {
        face: {
          kind: "decl",
          args: [name("face"), data("metricsOfFace")],
          check(call, ctx) {
            const seen = new Set();
            for (const run of call.args[1].widths) {
              for (const ch of run.chars) {
                const code = ch.charCodeAt(0);
                if (code < 32 || code > 126) ctx.error("F002", `'${ch}' is not printable ASCII, which is all the table holds`, { arg: 1, tip: "characters outside it take the face's fallback width" });
                else if (seen.has(ch)) ctx.error("F003", `'${ch}' is given two widths in one face`, { arg: 1, tip: "keep it in one run of widths" });
                seen.add(ch);
              }
            }
          },
        },
        start: { kind: "decl", args: [ref("face")], once: true },
      },
      check(record, ctx) {
        if (Object.keys(record.face ?? {}).length === 0) ctx.error("F001", "a typeface needs at least one face", { tip: 'add .face("<name>", { … })' });
      },
    },
  },
});
