import { defineDialect, vector, list, struct, enumOf, exact } from "kit/define";
import { surfacesOf } from "./trace.js";

const text = (s) => {
  const f = (v) => v.toFixed(2);
  const lines = [
    "EFL " + f(s.efl) + " mm   BFL " + f(s.bfl) + " mm" + (s.afocal ? "   (afocal)" : ""),
    "f/" + f(s.fNumber) + " (asked f/" + f(s.fNumberAsked) + ")   stop radius " + f(s.stopRadius) + " mm   field " + f(s.field) + " deg",
    "format " + s.formatWidth + " x " + s.formatHeight + " mm needs a " + f(s.coverageAngle) + " deg half field",
    "chief ray at image " + (s.chiefBlocked ? "blocked" : f(s.chiefHeight) + " mm") + "   blocked rays " + s.blockedRays + " of " + s.rays.length,
    "elements: " + s.elements.map((e) => e.glass).join(" "),
    "radii: " + s.handles.map((h) => "S" + h.surface + " " + h.radius).join(", "),
  ];
  return lines.join("\n");
};

// Wide enough for the lens and its focus, and independent of the radii, so a drag does not rescale the picture.
const extent = (record) => {
  const surfaces = surfacesOf(record);
  const length = surfaces.slice(0, -1).reduce((sum, s) => sum + (s.thickness ?? 0), 0);
  const diagonal = Math.hypot(record.format.width, record.format.height) / 2;
  const half = 1.3 * Math.max(diagonal, ...surfaces.map((s) => s.semi));
  return { min: [-Math.max(25, 0.35 * length), -half], max: [length + Math.max(120, length), half] };
};

export const lensDialect = defineDialect({
  name: "lens",
  numberType: "f64",
  types: { pt: vector(2, "f64") },
  spaces: { none: { pure: true } },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  frames: {
    section: { dims: 2, note: "the meridional cross-section in mm: x along the axis from the first vertex, y downward from the axis", extent },
    mm: { dims: 1, note: "a length in millimeters" },
  },
  state: {
    efl: "f64", bfl: "f64", afocal: "bool", imageZ: "f64", field: "f64", fNumber: "f64", fNumberAsked: "f64",
    stopZ: "f64", stopRadius: "f64", stopSemi: "f64", formatWidth: "f64", formatHeight: "f64", halfDiagonal: "f64",
    coverageAngle: "f64", chiefHeight: "f64", chiefBlocked: "bool", blockedRays: "f64",
    elements: list(struct({ glass: "str", nd: "f64", vd: "f64", outline: list("pt", 50) }), 39),
    handles: list(struct({ surface: "f64", radius: "f64", at: "pt", axis: "pt", to: "str" }), 40),
    rays: list(struct({ kind: enumOf(["axis", "field"]), blocked: "bool", points: list("pt", 42) }), 14),
  },
  ports: {
    out: {
      efl: { seam: "f64@mm", from: "efl", note: "paraxial effective focal length at the d line, mm (0 when afocal)" },
      bfl: { seam: "f64@mm", from: "bfl", note: "distance from the last surface to the paraxial focus, mm (0 when afocal)" },
    },
  },
  text,
});
