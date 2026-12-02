import { defineDialect, vector, enumOf, struct, list } from "kit/define";

export const lensbench = defineDialect({
  name: "lensbench",
  types: {
    pt: vector(2, "f64"),
  },
  objects: {
    Params: { label: "the params ($)", members: {} },
  },
  globals: { $: "Params" },
  params: { object: "Params", name: "$" },
  environment(program) {
    const members = {};
    for (const n of Object.keys(program.params ?? {})) members[n] = "f64";
    return { objects: { Params: { members } } };
  },
  files: {
    glasses: { kind: "json", path: "glasses.json", note: "the glass catalog: six-digit glass code to { nd, vd, source }" },
  },
  frames: {
    section: {
      dims: 2,
      note: "the cross-section in millimeters: x along the axis from the first vertex toward the image, y across it (down on screen)",
      extent: (record) => {
        const s = record.surface;
        let len = 0;
        let semi = 10;
        for (let i = 0; i < s.length; i++) {
          len += s[i].t ?? 0;
          if (s[i].size > semi) semi = s[i].size;
        }
        return { min: [-15, -(semi + 8)], max: [len + 130, semi + 8] };
      },
    },
  },
  state: {
    name: "str",
    sensor: "f64",
    fieldDeg: "f64",
    fnum: "f64",
    stopScale: "f64",
    ctl: "f64",
    nrays: "f64",
    chart: enumOf(["both", "axial", "field"]),
    efl: "f64",
    bfl: "f64",
    imageZ: "f64",
    imageHalf: "f64",
    hmax: "f64",
    ymax: "f64",
    surfaces: list(struct({
      z: "f64", r: "f64", semi: "f64", nd: "f64", vd: "f64", stop: "bool", glass: "str", stopSemi: "f64", hx: "f64", hy: "f64", target: "str",
    }), 40),
    rays: list(struct({ field: "bool", clipped: "bool", pts: list("pt", 20) }), 40),
    fanAxial: list("pt", 41),
    fanField: list("pt", 41),
    error: "str",
  },
  ports: {
    out: {
      efl: { seam: "f64", from: "efl", note: "effective focal length in mm, paraxial, d line" },
      bfl: { seam: "f64", from: "bfl", note: "back focal length in mm: last surface to the paraxial focus, d line" },
    },
    in: {
      aperture: { seam: "Event<{ value: f64 }>", note: "the working f-number: sets the width of the beam traced", delivery: { keepLast: 1 } },
      rays: { seam: "Event<{ value: f64 }>", note: "how many rays are drawn in each fan", delivery: { keepLast: 1 } },
      chart: { seam: "Event<{ value: 'both' | 'axial' | 'field' }>", note: "which ray fan the performance chart shows", delivery: { keepLast: 1 } },
    },
  },
  text(state) {
    return `${state.name}: EFL ${state.efl.toFixed(2)} mm, BFL ${state.bfl.toFixed(2)} mm, f/${state.fnum.toFixed(2)}, ${state.surfaces.length} surfaces, field ${state.fieldDeg.toFixed(1)} deg`
      + (state.error !== "" ? `, error: ${state.error}` : "");
  },
});
