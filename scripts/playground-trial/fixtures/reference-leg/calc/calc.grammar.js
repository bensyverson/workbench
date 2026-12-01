// @ts-nocheck
import { defineGrammar, name } from "kit/define";
import { calcDialect } from "./calc.dialect.js";

// A Program is only a named playground; its texts are the page's Controls.
export const calc = defineGrammar(calcDialect, {
  root: "calc",
  constructs: { calc: { opens: [name()], slots: {} } },
});
