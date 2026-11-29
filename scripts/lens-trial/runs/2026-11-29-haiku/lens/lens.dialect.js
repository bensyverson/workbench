import { defineDialect, list, struct, exact } from "kit/define";

// What a lens means. A Program declares its surfaces in order from the object
// side; the runtime (lens.runtime.js) traces rays through them and fills the
// state below. The Dialect only says what the run holds and how it is drawn.

const GLASS_NOTE = "glass codes are six digits, from glasses.json; \"air\" is a gap";

export const lens = defineDialect({
  name: "lens",
  numberType: "f64",
  types: {},
  spaces: { pure: { pure: true } },
  objects: {
    Params: { label: "the params ($)", members: {} },
  },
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
    glasses: { kind: "json", path: "glasses.json", note: "the glass table: nd and vd by six-digit code, from the patents' own tables (" + GLASS_NOTE + ")" },
  },
  frames: {
    lens: {
      dims: 2,
      note: "the optical axis runs along x, from the object side (small x) to the image side; y is the height above the axis, in mm",
      extent: () => ({ min: [-20, -60], max: [240, 60] }),
    },
  },
  ports: {
    out: {
      view: {
        seam: "Draw<700>@lens",
        note: "the cross-section: each glass element, the traced rays that reach the image plane, the axis, the image plane and the stop's blades",
        layers: [
          { each: "elems", from: (e) => ({ op: "line", points: [[e.ax, e.ay], [e.bx, e.by]], width: 0.6, stroke: "#2b4f7a" }) },
          { each: "rays", from: (r) => ({ op: "line", points: [[r.ax, r.ay], [r.bx, r.by]], width: 0.3, stroke: "#e8862a" }) },
          { each: "marks", from: (m) => ({ op: "line", points: [[m.ax, m.ay], [m.bx, m.by]], width: 0.5, stroke: "#666666" }) },
        ],
      },
      efl: { seam: "f64", from: "efl", note: "effective focal length in mm, paraxial, for the d line (nd)" },
      bfl: { seam: "f64", from: "bfl", note: "back focal length in mm: from the last surface to the paraxial focus, for the d line" },
    },
    in: {
      aperture: { seam: "Event<{ value: f64 }>", note: "the f-number: sets the entrance pupil to the focal length over twice this" },
      field: { seam: "Event<{ value: f64 }>", note: "the field half-angle in degrees, from the object at infinity" },
    },
  },
  state: {
    efl: "f64",
    bfl: "f64",
    fNumber: "f64",
    fieldAngle: "f64",
    imageHeight: "f64",
    designF: "f64",
    elems: list(struct({ ax: "f64", ay: "f64", bx: "f64", by: "f64" }), 512),
    rays: list(struct({ ax: "f64", ay: "f64", bx: "f64", by: "f64" }), 160),
    marks: list(struct({ ax: "f64", ay: "f64", bx: "f64", by: "f64" }), 8),
    grips: list(struct({ x: "f64", y: "f64", ux: "f64", uy: "f64", addr: "str" }), 12),
  },
  text(state) {
    return "EFL " + state.efl + " mm   BFL " + state.bfl + " mm   f/" + state.fNumber + "   field " + state.fieldAngle + " deg";
  },
});
