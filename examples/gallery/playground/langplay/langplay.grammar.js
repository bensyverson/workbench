import { defineGrammar, name } from "kit/define";
import { langplayDialect } from "./langplay.dialect.js";

export const langplay = defineGrammar(langplayDialect, {
  root: "playground",
  constructs: {
    playground: { opens: [name()], slots: {} },
  },
});
