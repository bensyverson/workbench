import { defineDialect } from "kit/define";

// A screen computes nothing: no lambdas, no state, no ports of its own.
export const screenDialect = defineDialect({ name: "screen" });
