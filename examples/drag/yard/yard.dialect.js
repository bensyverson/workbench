import { defineDialect, exact, list, struct } from "kit/define";

// Trucks in a yard (a fixture of the render view's drag): each truck stands at a point of the yard's own frame, and a
// drag moves it. A preview moves it and a cancel puts it back, so the step keeps where it was.

export const yardDialect = defineDialect({
  name: "yard",
  numberType: "f64",
  text: (s) => s.trucks.map((t) => `truck ${t.id} at (${t.x}, ${t.y})`).join("\n"),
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
    trucks: list(struct({ id: "f64", x: "f64", y: "f64" }), 8),
    carried: "f64", fromX: "f64", fromY: "f64",
  },
  frames: { lot: { dims: 2, note: "meters; x right, y down", extent: () => ({ min: [0, 0], max: [100, 60] }) } },
  ports: {
    in: {
      move: {
        seam: "Event<{ id: f64, to: point2@lot, phase: 'preview' | 'commit' | 'cancel' | 'outside' = 'commit' }>",
        note: "a truck dragged to a point of the yard; phase says how far the drag is",
      },
    },
    out: {},
  },
});
