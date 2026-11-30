import { defineDialect, exact } from "kit/define";

// A badge (a view fixture, not a founding example): it shows a number another part sends it over a wire, and counts
// its own beats. Its frame is in cells, so a workbench places its view over another part's by a frame edge.

export const badgeDialect = defineDialect({
  name: "badge",
  numberType: "f64",
  text: (s) => `n ${s.n}, beat ${s.beats}`,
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
  state: { n: "f64", beats: "f64" },
  frames: { c: { dims: 2, note: "cells", extent: () => ({ min: [0, 0], max: [10, 5] }) } },
  ports: {
    in: { n: { seam: "f64", default: 0, note: "the number to show" } },
    out: {},
  },
});
