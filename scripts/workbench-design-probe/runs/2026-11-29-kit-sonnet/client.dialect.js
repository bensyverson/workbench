import { defineDialect, exact } from "kit/define";

// A client description holds no lambdas and no run state: this Dialect only names the language.
export const clientDialect = defineDialect({
  name: "client",
  numberType: "f64",
  spaces: { none: { pure: true } },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  text() { return "a client description; it has no run state of its own"; },
});
