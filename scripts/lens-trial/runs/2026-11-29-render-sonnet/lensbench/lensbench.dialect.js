import { defineDialect, vector, exact, list, struct } from "kit/define";
import { boundsOf } from "./bench.js";

const point = list("vec2", 64);

export const lensbenchDialect = defineDialect({
  name: "lensbench",
  numberType: "f64",
  types: { vec2: vector(2, "f64") },
  spaces: { ui: { pure: true } },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  state: {
    title: "str",
    efl: "f64", bfl: "f64", afocal: "bool",
    address: "str", field: "f64", fnumber: "f64", effective: "f64", stopLimited: "bool",
    film: struct({ width: "f64", height: "f64", diagonal: "f64", coverage: "f64", address: "str" }),
    stop: struct({ z: "f64", opening: "f64", rim: "f64" }),
    image: struct({ shown: "bool", z: "f64", half: "f64" }),
    axis: point,
    elements: list(struct({ glass: "str", outline: list("vec2", 128), label: "vec2", below: "bool" }), 64),
    rays: list(struct({ kind: "str", reaches: "bool", points: point }), 32),
    handles: list(struct({ surface: "f64", radius: "f64", at: "vec2", target: "str" }), 62),
    surfaces: list(struct({
      number: "f64", stop: "bool", curved: "bool", radius: "f64", hasThickness: "bool",
      thickness: "f64", glass: "str", size: "f64", address: "str",
    }), 62),
  },
  frames: {
    section: {
      dims: 2,
      note: "the meridional cross-section in mm: x along the axis from the first vertex toward the image, y downward from the axis",
      extent: (record) => {
        const b = boundsOf(record);
        return { min: [b.zMin, -b.half], max: [b.zMax, b.half] };
      },
    },
    mm: { dims: 1, note: "millimeters, a length" },
  },
  ports: {
    in: {
      field: { seam: "Event<{ value: f64 }>", note: "field angle in degrees off axis, 0 to 30", delivery: { keepLast: 1 } },
      fnumber: { seam: "Event<{ value: f64 }>", note: "aperture as an f-number, 1 to 22", delivery: { keepLast: 1 } },
    },
    out: {
      efl: { seam: "f64@mm", from: "efl", note: "paraxial effective focal length at the d line; 0 when the lens is afocal" },
      bfl: { seam: "f64@mm", from: "bfl", note: "distance from the last surface to the paraxial focus; 0 when afocal" },
    },
  },
  text(state) {
    const n = (v) => v.toFixed(2);
    const rows = state.surfaces.map((s) =>
      `${s.number}  R ${s.curved ? n(s.radius) : "flat"}  t ${s.hasThickness ? n(s.thickness) : "-"}  ${s.stop ? "STOP" : s.glass || "air"}  sd ${n(s.size)}`);
    return [
      `${state.title}: EFL ${n(state.efl)} mm, BFL ${n(state.bfl)} mm${state.afocal ? " (afocal)" : ""}`,
      `f/${n(state.effective)}, field ${n(state.field)} deg, ${state.rays.filter((r) => r.reaches).length}/${state.rays.length} rays reach`,
      ...rows,
    ].join("\n");
  },
});
