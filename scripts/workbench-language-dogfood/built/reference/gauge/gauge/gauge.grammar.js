import { defineGrammar, name, data } from "kit/define";
import { gaugeDialect } from "./gauge.dialect.js";

// gauge("<name>").dial("<dial>", { min, max, limit })
export const gauge = defineGrammar(gaugeDialect, {
  root: "gauge",
  constructs: { gauge: { opens: [name()], slots: {
    dial: { kind: "decl", args: [name("dial"), data({ min: "number", max: "number", limit: "number" })] },
  } } },
});
