import { defineDialect } from "kit/define";

// The screen language has no lambdas and no run: it only holds Programs and arranges them.
export const screenDialect = defineDialect({ name: "screen" });
