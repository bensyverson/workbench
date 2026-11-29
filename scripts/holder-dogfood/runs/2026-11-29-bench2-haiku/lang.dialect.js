import { defineDialect } from "kit/define";

// The screen holds parts and wires their ports. It computes nothing, so it has
// no types, no operations, no state and no run: a Dialect with only a name.
export const screenDialect = defineDialect({ name: "screen" });
