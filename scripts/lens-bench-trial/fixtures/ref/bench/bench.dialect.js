import { defineDialect, vector, list, struct, exact } from "kit/define";

// The checker's reference Lens Bench (fixtures only, never a leg's input): a lens as a list of surfaces, a glass
// catalog read from a data file, a sensor param, two views (a section and a performance chart).

export const benchDialect = defineDialect({
  name: "bench",
  numberType: "f64",
  types: { v2: vector(2, "f64") },
  text: (s) => `efl ${s.efl} bfl ${s.bfl}`,
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} } },
  globals: { $: "Params" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  environment(program) {
    const members = {};
    for (const n of Object.keys(program.params ?? {})) members[n] = "f64";
    return { objects: { Params: { members } } };
  },
  files: { glasses: { kind: "json", path: "glasses.json", note: "the glass catalog: nd and vd by six-digit glass code" } },
  state: {
    efl: "f64", bfl: "f64", fnum: "f64", sensor: "f64",
    surfaces: list(struct({ z: "f64", semi: "f64", radius: "str" }), 32),
    stopAt: "f64",
    rays: list(struct({ points: list("v2", 34) }), 8),
    fanAxis: list(struct({ p: "f64", e: "f64" }), 24),
    fanField: list(struct({ p: "f64", e: "f64" }), 24),
  },
  frames: { mm: { dims: 2, note: "millimeters: x along the axis from the first surface, y up from the axis", extent: () => ({ min: [-10, -60], max: [200, 60] }) } },
  ports: {
    in: { aperture: { seam: "Event<{ value: f64 }>", note: "the f-number", delivery: { keepLast: 4 } } },
    out: {
      efl: { seam: "f64", from: "efl", note: "effective focal length, mm" },
      bfl: { seam: "f64", from: "bfl", note: "back focal length, mm" },
    },
  },
});
