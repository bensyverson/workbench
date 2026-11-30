import { defineGrammar, name, data, program } from "kit/define";
import { layoutDialect } from "./layout.dialect.js";

// layout("<name>").face(<face>).page({ width, height }).text({ role: "<a face's name>", words: "<words>" })
export const layout = defineGrammar(layoutDialect, {
  root: "layout",
  constructs: { layout: { opens: [name()], slots: {
    face: { kind: "decl", args: [program("face", { dialect: "face" })] },
    page: { kind: "decl", args: [data({ width: "number", height: "number" })], once: true, required: true },
    text: { kind: "decl", args: [data({ role: "string", words: "string" })] },
  } } },
});
