// SPIKE (leaf lE1NU0, 2026-11-29): the glue's meaning as a Dialect. Not kept code.
// A workbench Program has no Runtime Lambda, no run state of its own and no text view, yet defineDialect demands a
// number type, spaces, targets, slots and text(state) (D001, D020: probes/api-limits.js). The five keys below marked
// "demanded" say nothing about a workbench; they are the Definition API's lambda machinery, required of a language
// that has none.
import { defineDialect, exact } from "../../kit/define/index.js";

export const workbenchDialect = defineDialect({
  name: "workbench",
  numberType: "f64",                                      // demanded: there is no number in a lambda to type
  spaces: {},                                             // demanded: no lambda runs anywhere
  targets: { js: { accepts: "*", compare: exact() } },    // demanded: nothing is emitted
  slots: {},                                              // demanded: no slot takes a lambda
  text: () => "",                                         // demanded: a workbench's text is its parts' texts, which only a run of them has
});
