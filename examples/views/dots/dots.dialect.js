import { defineDialect, exact, list, struct } from "kit/define";

// Dots on a field (a view fixture, not a founding example): each dot has a radius and a position in field units,
// and the part counts the pokes it is sent. Its two views are web views (dots.ui.js); nothing here draws.

export const dotsDialect = defineDialect({
  name: "dots",
  numberType: "f64",
  text: (s) => [`poked ${s.poked}`, ...s.dots.map((d, i) => `dot ${i}: r ${d.r} at (${d.x}, ${d.y})`)].join("\n"),
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} }, Math: { label: "Math", members: { max: { fn: { params: ["f64", "f64"], returns: "f64" } } } } },
  globals: { $: "Params", Math: "Math" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  environment(program) {
    const params = {};
    for (const n of Object.keys(program.params ?? {})) params[n] = "f64";
    return { objects: { Params: { members: params } } };
  },
  state: {
    poked: "f64",
    dots: list(struct({ x: "f64", y: "f64", r: "f64", radius: "str", at: "str" }), 8),
  },
  frames: { u: { dims: 2, note: "field units", extent: () => ({ min: [0, 0], max: [200, 100] }) } },
  ports: {
    in: { poke: { seam: "Event<{ value: f64 }>", note: "a poke and its strength" } },
    out: { poked: { seam: "f64", from: "poked", note: "the strength of every poke so far, summed" } },
  },
});
