import { defineDialect } from "kit/define";

// The sheet language has no lambdas and no run: a sheet is data that is checked.
export const sheetDialect = defineDialect({ name: "sheet" });
