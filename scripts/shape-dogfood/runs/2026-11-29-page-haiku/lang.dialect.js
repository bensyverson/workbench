import { defineDialect } from "kit/define";

// A layout language with no lambdas and no run: no slots, no state, no text.
export const screenLayout = defineDialect({ name: "screen-layout" });
