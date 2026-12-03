import { defineDialect, vector, enumOf, struct, list } from "kit/define";
import { codeIndex } from "./optics/geometry.js";
import { firstOrder } from "./optics/paraxial.js";
import { INFINITY_MM } from "./optics/setup.js";

const ceil5 = (x) => Math.ceil(x / 5) * 5;

/** The frame's extent from the record alone, with each glass's index read from its code (no catalog here). */
function sectionExtent(record) {
  const s = record.surface;
  let z = 0;
  let semi = 10;
  const surf = s.map((x) => {
    const nd = x.glass === "air" ? 1 : codeIndex(x.glass).nd;
    const out = { z, c: x.radius === 0 ? 0 : 1 / x.radius, n: [nd, nd, nd], t: x.t ?? 0, stop: x.stop === true };
    z += x.t ?? 0;
    if (x.size > semi) semi = x.size;
    return out;
  });
  const dist = record.params.objdist.value;
  const fo = firstOrder({ surf }, dist < INFINITY_MM ? dist : 0);
  const image = fo.ok ? fo.imgZ[1] : z * 2;
  const half = record.params.sensor.value / 2;
  return {
    min: [dist < INFINITY_MM ? -ceil5(Math.min(dist, 300) + 10) : -15, -ceil5(Math.max(semi, half) + 8)],
    max: [ceil5(Math.max(z, image) + 12), ceil5(Math.max(semi, half) + 8)],
  };
}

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
    glasses: { kind: "csv", path: "glasses.csv", note: "the glass catalog, one row per glass: code (six digits), name, nd, vd, source" },
  },
  frames: {
    section: {
      dims: 2,
      note: "the cross-section in millimeters: x along the axis from the first vertex toward the image, y across it (down on screen)",
      extent: sectionExtent,
    },
    mm: { dims: 1, note: "millimeters: focal length and sensor width" },
    ahead: { dims: 1, note: "millimeters in front of the first vertex, along the axis" },
  },
  state: {
    name: "str",
    ok: "bool",
    error: "str",
    efl: "f64", bfl: "f64", ttl: "f64", epd: "f64", fnum: "f64", fnumReq: "f64", widest: "bool", mag: "f64", objDist: "f64",
    sensorW: "f64", sensorH: "f64", sensorDiag: "f64", fovD: "f64", fovH: "f64", fovV: "f64",
    imgZ: "f64", chroma: "f64",
    focus: "f64", bestFocus: "f64", row: "f64",
    format: enumOf(["custom", "full-frame", "aps-c", "micro-4-3", "1-inch", "medium"]),
    wave: enumOf(["d", "FdC"]),
    field: enumOf(["axis", "mid", "edge"]),
    nrays: "f64", nuMax: "f64", wSpot: "f64", wFocal: "f64", wTrack: "f64",
    surfaces: list(struct({
      z: "f64", r: "f64", semi: "f64", nd: "f64", vd: "f64", stop: "bool", glass: "str", rs: "f64",
      hx: "f64", hy: "f64", slope: "f64", sx: "f64", sy: "f64", tr: "str", ts: "str", tg: "str", ndUp: "str", ndDown: "str", vdUp: "str", vdDown: "str",
    }), 20),
    gaps: list(struct({ x: "f64", t: "f64", tt: "str" }), 19),
    rays: list(struct({ field: "f64", wave: "f64", clipped: "bool", pts: list("pt", 24) }), 100),
    fanT: list(struct({ wave: "f64", pts: list("pt", 41) }), 3),
    fanS: list(struct({ wave: "f64", pts: list("pt", 41) }), 3),
    spots: list(struct({ field: "f64", wave: "f64", x: "f64", y: "f64" }), 560),
    fields: list(struct({ frac: "f64", deg: "f64", h: "f64", rms: "f64", geo: "f64", vign: "f64", airy: "f64" }), 3),
    mtf: list(struct({ field: "f64", dir: "f64", v: list("f64", 41) }), 6),
    diffraction: list("f64", 41),
    lsa: list(struct({ wave: "f64", pts: list("pt", 21) }), 3),
    curv: list(struct({ f: "f64", h: "f64", t: "f64", s: "f64", dist: "f64", ok: "bool" }), 11),
    catalog: list(struct({ code: "str", name: "str", nd: "f64", vd: "f64" }), 80),
    warnings: list("str", 24),
  },
  ports: {
    out: {
      camera: {
        seam: "{ focal: f64@mm, aperture: f64, focus: f64@ahead, sensor: f64@mm }",
        // A lambda cannot read an imported constant: 1000000 is INFINITY_MM, and the state's objDist is 0 at infinity.
        from: (s) => ({ focal: s.efl, aperture: s.epd > 0 ? s.efl / s.epd : s.fnumReq, focus: s.objDist > 0 ? s.objDist : 1000000, sensor: s.sensorW }),
        note: "the lens as a camera: focal length (0 while it forms no real image), f-number (focal length over entrance pupil), the object distance it is set for (1000000 for infinity), sensor width",
      },
      efl:{ seam: "f64", from: "efl", note: "effective focal length in mm, paraxial, d line" },
      bfl: { seam: "f64", from: "bfl", note: "back focal length in mm: last surface to the focused image plane, d line" },
      ttl: { seam: "f64", from: "ttl", note: "total track in mm: first vertex to the last vertex" },
    },
    in: {
      row: { seam: "Event<{ value: f64 }>", note: "which surface the prescription table edits", delivery: { keepLast: 1 } },
      focus: { seam: "Event<{ value: f64 }>", note: "how far the image plane sits beyond the paraxial focus, mm", delivery: { keepLast: 1 } },
      autofocus: { seam: "Event<{ best: bool }>", note: "true moves the image plane to the best focus over the field", delivery: { keepLast: 1 } },
      format: { seam: "Event<{ value: 'custom' | 'full-frame' | 'aps-c' | 'micro-4-3' | '1-inch' | 'medium' }>", note: "a standard sensor format, or custom for the sensor param", delivery: { keepLast: 1 } },
      wave: { seam: "Event<{ value: 'd' | 'FdC' }>", note: "one wavelength, or three", delivery: { keepLast: 1 } },
      field: { seam: "Event<{ value: 'axis' | 'mid' | 'edge' }>", note: "the field point the ray fan chart shows", delivery: { keepLast: 1 } },
      rays: { seam: "Event<{ value: f64 }>", note: "how many rays are drawn in each fan of the cross-section", delivery: { keepLast: 1 } },
      mtfmax: { seam: "Event<{ value: f64 }>", note: "the highest spatial frequency of the MTF chart, cycles per mm", delivery: { keepLast: 1 } },
      wspot: { seam: "Event<{ value: f64 }>", note: "optimizer priority: small spots", delivery: { keepLast: 1 } },
      wfocal: { seam: "Event<{ value: f64 }>", note: "optimizer priority: hold the focal length", delivery: { keepLast: 1 } },
      wtrack: { seam: "Event<{ value: f64 }>", note: "optimizer priority: a short distance from the first vertex to the image", delivery: { keepLast: 1 } },
    },
  },
  text(state) {
    const head = `${state.name}: EFL ${state.efl.toFixed(2)} mm, BFL ${state.bfl.toFixed(2)} mm, f/${state.fnum.toFixed(2)}, ${state.surfaces.length} surfaces, field ${state.fovD.toFixed(1)} deg`;
    const issues = state.warnings.length > 0 ? `, ${state.warnings.length} warning(s)` : "";
    return head + issues + (state.error !== "" ? `, error: ${state.error}` : "");
  },
});
