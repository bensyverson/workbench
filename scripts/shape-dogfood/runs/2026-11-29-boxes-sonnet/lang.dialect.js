import { defineDialect } from "kit/define";

// No lambdas and no run: a page is data only.
export const pageDialect = defineDialect({ name: "pageboxes" });
