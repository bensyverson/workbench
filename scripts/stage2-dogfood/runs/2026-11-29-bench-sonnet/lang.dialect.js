import { defineDialect } from "kit/define";

// No lambdas and no run of its own: the Program, as written, is what a model reads.
export const screenDialect = defineDialect({ name: "screen" });
