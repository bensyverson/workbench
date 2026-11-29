import { defineDialect } from "kit/define";

// A sheet is checked data: no lambdas, no run.
export const sheetDialect = defineDialect({ name: "sheet" });
