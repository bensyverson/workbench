import { defineDialect, exact, list, struct } from "kit/define";

// A package that holds the composer's own logic between other packages (a probe, not a kit feature). It knows no
// other package's vocabulary: a Program declares named numbers it remembers, named numbers it is fed, named Events
// that change what it remembers, and one number it computes from both. Every rule is a lambda of that Program.

export const glueDialect = defineDialect({
  name: "glue",
  numberType: "f64",
  spaces: { calc: { pure: true } },
  objects: {
    Math: { label: "Math", members: {
      abs: { fn: { params: ["f64"], returns: "f64" } },
      min: { fn: { params: ["f64", "f64"], rest: "f64", returns: "f64" } },
      max: { fn: { params: ["f64", "f64"], rest: "f64", returns: "f64" } },
      round: { fn: { params: ["f64"], returns: "f64" } },
      sqrt: { fn: { params: ["f64"], returns: "f64" } },
    } },
    Params: { label: "the params ($)", members: {} },
    Memory: { label: "the remembered numbers", members: {} },
    Values: { label: "the fed numbers", members: {} },
  },
  globals: { Math: "Math", $: "Params" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {
    on: { params: [struct({ value: "f64" }), "Memory", "Values"], returns: "f64", space: "calc" },
    give: { params: ["Memory", "Values"], returns: "f64", space: "calc" },
  },
  params: { object: "Params", name: "$" },
  environment(program) {
    const numbers = (decls) => Object.fromEntries(Object.keys(decls ?? {}).map((n) => [n, "f64"]));
    const memory = numbers(program.memory);
    return {
      objects: { Params: { members: numbers(program.params) }, Memory: { members: memory }, Values: { members: numbers(program.values) } },
      state: memory,
    };
  },
  state: {
    label: "str",
    result: "f64",
    memory: struct({}, { extensible: true }),
    fed: list(struct({ name: "str", value: "f64" })),
  },
  ports: {
    in: {
      value: { each: "values", seam: "f64", required: true, note: "a number the Program's lambdas read by this name" },
      event: { each: "events", seam: "Event<{ value: f64 }>", note: "each record changes one remembered number, as the Program's lambda for this name says" },
    },
    out: { result: { seam: "f64", from: "result", note: "the number the Program computes from what it remembers and what it is fed" } },
  },
  text: (s) => `${s.label}: ${s.result}`,
});
