import { defineDialect, exact, list, struct } from "kit/define";

// The lens bench (a non-founding workbench, project/2026-11-27-controls-draft.md): lenses on a 100 by 100 bench, each
// with a radius and a position. Its picture is a view (lens.ui.js); nothing here draws. Each lens carries the
// addresses of its call's arguments, which its Grips write to.

export const lensDialect = defineDialect({
  name: "lens",
  numberType: "f64",
  text: (s) => s.lenses.map((l, i) => `lens ${i}: r ${l.r} at (${l.x}, ${l.y})`).join("\n"),
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} } },
  globals: { $: "Params" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  environment(program) {
    const params = {};
    for (const n of Object.keys(program.params ?? {})) params[n] = "f64";
    return { objects: { Params: { members: params } } };
  },
  state: {
    lenses: list(struct({ x: "f64", y: "f64", r: "f64", radius: "str", at: "str" }), 8),
  },
  frames: { u: { dims: 2, note: "bench units: x to the right and y down from the bench's top left corner", extent: () => ({ min: [0, 0], max: [100, 100] }) } },
  ports: { in: {}, out: {} },
});
