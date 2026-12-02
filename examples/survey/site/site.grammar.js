import { defineGrammar, name, data, listOf } from "kit/define";
import { siteDialect } from "./site.dialect.js";

// A site is named. It declares its size in meters, then its samples: each one by hand (a position and a worth), or a
// grid of them, rows by cols, spread evenly over the ground and worth 1 each. At most 64 samples in all.
// It also declares its probes by name, `.probe("<name>")`, none or many; a workbench wires something's position to each.
export const site = defineGrammar(siteDialect, {
  root: "site",
  params: { slot: "param" },
  constructs: {
    site: {
      opens: [name()],
      slots: {
        param: { kind: "decl", args: [name("param"), data({ value: "number", min: "number", max: "number" })], as: "params" },
        size: { kind: "decl", args: [data({ width: data("number", { min: 20, max: 1000 }), height: data("number", { min: 20, max: 1000 }) })], once: true, required: true },
        sample: { kind: "decl", args: [data({ at: data(listOf(data("number", { min: 0, max: 1000 }))), worth: data("number", { min: 1, max: 100 }) })] },
        probe: { kind: "decl", args: [name("probes")] },
        grid: { kind: "decl", args: [data({ rows: data("number", { min: 1, max: 6, whole: true }), cols: data("number", { min: 1, max: 8, whole: true }) })], once: true },
      },
    },
  },
});
