import { defineDialect, exact } from "kit/define";

// A tally (a stacked-views example, not a founding one): it counts the finds it is told of and adds up their points,
// and shows how many are left, a number another package sends it. Its frame is a plate measured in cells, so a workbench
// places its view over another package's by a frame edge. Its picture is a view (tally.ui.js); nothing here draws.

export const tallyDialect = defineDialect({
  name: "tally",
  numberType: "f64",
  text: (s) => `${s.title}: ${s.found} found, ${s.points} points, ${s.left} left`,
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} }, In: { label: "the inputs (inp)", members: {} } },
  globals: { $: "Params", inp: "In" },
  inputs: { object: "In", name: "inp" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  environment(program) {
    const params = {};
    for (const n of Object.keys(program.params ?? {})) params[n] = "f64";
    return { objects: { Params: { members: params } } };
  },
  state: { title: "str", found: "f64", points: "f64", left: "f64" },
  frames: { c: { dims: 2, note: "cells of the plate: x to the right and y down from its top left corner", extent: () => ({ min: [0, 0], max: [60, 8] }) } },
  ports: {
    in: {
      mark: { seam: "Event<{ points: f64 }>", note: "one find: it is counted, and its points are added" },
      left: { seam: "f64", default: 0, note: "how many are still to find" },
    },
    out: {},
  },
});
