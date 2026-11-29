import { defineDialect } from "kit/define";

// A printed sheet is data only: no lambdas, no run, no screen.
export const sheetDialect = defineDialect({ name: "sheet" });
