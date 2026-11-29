import { defineDialect } from "kit/define";

// A client is a description only: no lambdas, no run of its own.
export const clientDialect = defineDialect({ name: "client" });
