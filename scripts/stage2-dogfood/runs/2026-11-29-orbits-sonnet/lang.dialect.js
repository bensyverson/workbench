import { defineDialect } from "kit/define";

// A data-only language: no lambdas, no state, no ports (REPORT.md, section 6).
export const orbitsDialect = defineDialect({ name: "orbits" });
