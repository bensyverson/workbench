import { defineDialect, vector, list, struct, exact } from "kit/define";

// The checker's reference Lens Bench (fixtures only, never a leg's input): a lens as a list of surfaces, traced in the
// runtime; the picture is the surfaces as vertical lines and the traced rays as polylines.

export const opticDialect = defineDialect({
  name: "optic",
  numberType: "f64",
  types: { v2: vector(2, "f64") },
  text: (s) => `efl ${s.efl} bfl ${s.bfl}`,
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} } },
  globals: { $: "Params" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  environment() { return { objects: { Params: { members: {} } } }; },
  state: {
    efl: "f64", bfl: "f64", field: "f64", fnum: "f64",
    surfaces: list(struct({ z: "f64", semi: "f64", radius: "str" }), 32),
    rays: list(struct({ points: list(list("f64", 2), 34) }), 6),
  },
  frames: { mm: { dims: 2, note: "millimeters: x along the axis from the first surface, y up from the axis", extent: () => ({ min: [-10, -60], max: [200, 60] }) } },
  ports: {
    in: {
      field: { seam: "Event<{ value: f64 }>", note: "the field half-angle in degrees", delivery: { keepLast: 4 } },
      aperture: { seam: "Event<{ value: f64 }>", note: "the f-number", delivery: { keepLast: 4 } },
    },
    out: {
      efl: { seam: "f64", from: "efl", note: "effective focal length, mm" },
      bfl: { seam: "f64", from: "bfl", note: "back focal length, mm" },
      view: {
        seam: "Draw<64>@mm",
        note: "the cross-section and the rays",
        layers: [
          { each: "surfaces", from: (sf) => ({ op: "line", points: [[sf.z, -sf.semi], [sf.z, sf.semi]], width: 1, stroke: "#7fd3ff" }) },
          { each: "rays", from: (r) => ({ op: "line", points: r.points, width: 1, stroke: "#ffcc66" }) },
        ],
      },
    },
  },
});
