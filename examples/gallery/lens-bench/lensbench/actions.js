// The actions: the optimizer (writes radii back as one edit) and two exports.
import { optimizeRadii } from "./optics/optimize.js";

const catalogOf = (state) => Object.fromEntries(state.catalog.map((g) => [g.code, { nd: g.nd, vd: g.vd }]));
const bytesOf = (text) => new TextEncoder().encode(text);
const g6 = (x) => String(Number(x.toPrecision(10)));

/** Improves the radii against the weights in the Controls; one edit per changed radius, one undo step. */
export async function optimize({ record, state, params, pause, progress }) {
  const values = { sensor: params.sensor, fnumber: params.fnumber, objdist: params.objdist };
  const weights = { spot: state.wSpot, focal: state.wFocal, length: state.wTrack };
  const result = await optimizeRadii(record.surface, catalogOf(state), values, weights, state.wave, async (f) => {
    progress(f);
    await pause();
  });
  if (result.radii.length === 0) throw new Error("no change improves the merit for these priorities: this lens is at a local optimum, or change the priorities");
  return result.radii.map(([i, value]) => ({ to: `arg.${record.name}.surface#${i}:0.radius`, value }));
}

/** The prescription as a table: one row per surface. */
export function exportCsv({ record, state }) {
  const cat = catalogOf(state);
  const rows = ["surface,radius_mm,thickness_mm,glass,nd,vd,semi_diameter_mm,stop"];
  record.surface.forEach((s, i) => {
    const g = cat[s.glass];
    rows.push([i + 1, s.radius, s.t ?? state.bfl, s.glass, g === undefined ? 1 : g.nd, g === undefined ? "" : g.vd, s.size, s.stop === true ? "stop" : ""].join(","));
  });
  return { name: `${record.name}.csv`, type: "text/csv", bytes: bytesOf(rows.join("\n") + "\n") };
}

/** A Zemax-style sequential file: model glasses by nd and vd, curvature, thickness, semi-diameter. Not checked against Zemax itself. */
export function exportZmx({ record, state }) {
  const cat = catalogOf(state);
  const out = ["VERS 190101", "UNIT MM X W X CM MR CPMM", `NAME ${record.name}`, `ENPD ${g6(state.epd)}`, "SURF 0", "  TYPE STANDARD", "  CURV 0.0", "  DISZ INFINITY"];
  record.surface.forEach((s, i) => {
    out.push(`SURF ${i + 1}`, "  TYPE STANDARD", `  CURV ${g6(s.radius === 0 ? 0 : 1 / s.radius)}`, `  DISZ ${g6(s.t ?? state.bfl)}`);
    if (s.stop === true) out.push("  STOP");
    const g = cat[s.glass];
    if (g !== undefined) out.push(`  GLAS ___BLANK 1 0 ${g6(g.nd)} ${g6(g.vd)} 0 0 0 0 0 0`);
    out.push(`  DIAM ${g6(s.size)} 1 0 0 1 ""`);
  });
  out.push(`SURF ${record.surface.length + 1}`, "  TYPE STANDARD", "  CURV 0.0", "  DISZ 0.0", `  DIAM ${g6(state.sensorDiag / 2)} 1 0 0 1 ""`);
  return { name: `${record.name}.zmx`, type: "text/plain", bytes: bytesOf(out.join("\n") + "\n") };
}
