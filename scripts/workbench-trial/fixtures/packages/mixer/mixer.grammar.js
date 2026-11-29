import { defineGrammar, name } from "kit/define";
import { mixerDialect } from "./mixer.dialect.js";

// mixer("<name>"): a mixer has nothing to declare.
export const mixer = defineGrammar(mixerDialect, { root: "mixer", constructs: { mixer: { opens: [name()], slots: {} } } });
