import { defineRuntime } from "kit/define";
import { glue } from "./glue.grammar.js";

// Instant by instant: each Event record, oldest first, changes the one remembered number its name's lambda says,
// then the Program's number is computed again. It steps only when something arrives or changes.

const MAX_PER_STEP = 4;

/** The Program's number from what is remembered and fed now. */
const given = (kernels, record, memory, fed) => kernels[`${record.name}.give`](memory, fed);

const shown = (fed) => Object.entries(fed).map(([name, value]) => ({ name, value }));

export const glueRuntime = defineRuntime(glue, {
  clock: () => ({ demand: true }),
  init(record, { kernels }) {
    const memory = { ...record.memory };
    // no value has arrived yet: each reads zero until the first step
    const fed = Object.fromEntries(Object.keys(record.values ?? {}).map((n) => [n, 0]));
    const first = given(kernels, record, memory, fed);
    // a rule that divides by a value is not finite over those zeros, and a state holds finite numbers only
    return { label: record.label ?? record.name, result: Number.isFinite(first) ? first : 0, memory, fed: shown(fed) };
  },
  step(state, { record, kernels, inputs }) {
    const fed = { ...inputs.value };
    const arrived = Object.entries(inputs.event)
      .flatMap(([name, records]) => records.map((r) => ({ name, r })))
      .sort((a, b) => a.r.$T - b.r.$T);
    let memory = state.memory;
    for (const { name, r } of arrived) {
      const cell = record.events[name][0];
      memory = { ...memory, [cell]: kernels[`${record.name}.event.${name}`](r, memory, fed) };
    }
    return { ...state, memory, fed: shown(fed), result: given(kernels, record, memory, fed) };
  },
  events: { in: { event: MAX_PER_STEP } },
});
