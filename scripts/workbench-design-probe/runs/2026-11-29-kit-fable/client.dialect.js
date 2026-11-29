import { defineDialect, exact } from "kit/define";

// The client language holds no lambdas: a client is plain declarations.
// So the Dialect has no types, no operations and no slot conventions.
export const clientDialect = defineDialect({
  name: "client",
  numberType: "f64",
  spaces: { page: { pure: true } },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  text(state) {
    return "client: a description of a workbench page; it has no run state of its own";
  },
});
