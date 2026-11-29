import { defineDialect, vector, enumOf, list, struct, exact } from "kit/define";

// A lens: surfaces in order from the object side. Each surface is a sphere (radius, mm; 0 is a flat
// surface), the air gap or glass thickness after it (mm), the medium after it (a glass code from
// glasses.json, or "air"), its semi-diameter (mm), and whether the aperture stop is on it.
// The trace itself is in lens.runtime.js; this file says what the run's state holds.
export const lensDialect = defineDialect({
  name: "lens",
  numberType: "f64",
  types: { pt: vector(2, "f64") },                       // [z, y] in mm, z along the axis from the first vertex
  spaces: { lens: { pure: true } },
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
  files: {
    glasses: { kind: "json", path: "glasses.json", note: "the glass table: nd and vd by six-digit glass code, with each source patent" },
  },
  frames: {
    mm: {
      dims: 2,
      note: "z along the optical axis, toward the image, from the first vertex; y across the axis; both in mm",
      extent: (record) => {
        let z = 0;
        let h = 0;
        for (const s of record.surface ?? []) {
          z += s.thickness ?? 0;
          h = Math.max(h, s.semi);
        }
        return { min: [-40, -(h + 14)], max: [z + 170, h + 14] };
      },
    },
  },
  ports: {
    out: {
      efl: { seam: "f64", from: "efl", note: "effective focal length in mm, paraxial, object at infinity, d line" },
      bfl: { seam: "f64", from: "bfl", note: "back focal length in mm: last surface to the paraxial focus" },
    },
  },
  state: {
    efl: "f64",
    bfl: "f64",
    fieldDeg: "f64",
    fNumber: "f64",
    caption: "str",
    error: "str",
    lines: list(struct({ a: "pt", b: "pt", kind: enumOf(["lens", "stop", "image", "axis", "ray", "miss"]) }), 900),
    handles: list(struct({ at: "pt", target: "str" }), 24),
  },
  text(state) {
    if (state.error !== "") return `lens: ${state.error}`;
    return `${state.caption}  (${state.lines.length} lines, ${state.handles.length} radii)`;
  },
});
