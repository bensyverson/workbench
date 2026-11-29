import { defineDialect } from "kit/define";

// The sheet language has no lambdas and no run: its Programs are read as written.
export const sheetDialect = defineDialect({ name: "sheet" });
