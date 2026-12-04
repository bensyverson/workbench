// The lens task's entry signatures: what each Bench function takes and gives. The harness owns this file; a leg reads a
// copy and may propose another signature in proposals.js. The types are kit/define's (API.md, "Types").
import { list, struct, opt, enumOf } from "../../../../kit/define/index.js";

/** One surface as the lens file writes it (the record before it is built). */
const WRITTEN = struct({ radius: "f64", t: "f64", glass: "str", size: "f64", stop: "bool" }, { optional: ["t", "stop"] });
const GLASS = struct({ code: "str", nd: "f64", vd: "f64" });
/** One surface as the tracer reads it. `n` is the index at F, d and C, the three wavelengths (w = 0, 1, 2). */
const SURFACE = struct({ z: "f64", r: "f64", c: "f64", semi: "f64", n: list("f64", 3), nd: "f64", vd: "f64", stop: "bool", glass: "str", t: "f64" });
const SYSTEM = struct({ surf: list(SURFACE, 20), stopI: "f64", rs: "f64" });
const FIRST_ORDER = struct({ ok: "bool", efl: "f64", imgZ: list("f64", 3), infZ: list("f64", 3), ys: "f64", mag: "f64", lastZ: "f64" });
const RAY = struct({ x: "f64", y: "f64", z: "f64", dx: "f64", dy: "f64", dz: "f64" });
const TRACE = struct(
  { ok: "bool", blocked: "bool", pts: list(list("f64", 2), 21), at: "f64", x: "f64", y: "f64", z: "f64", dx: "f64", dy: "f64", dz: "f64" },
  { optional: ["at", "x", "y", "z", "dx", "dy", "dz"] },
);
const CONFIG = struct({ dist: "f64", theta: "f64", height: "f64" });
const PARAMS = struct({ sensor: "f64", fnumber: "f64", objdist: "f64" });
const SETUP = struct({ ok: "bool", objDist: "f64", focus: "f64", half: "f64", fnumber: "f64", sensor: "f64", widest: "bool", fMax: "f64", fEff: "f64", zImg: "f64", epd: "f64", rs: "f64", fo: FIRST_ORDER });
const SPOT = struct({ w: "f64", x: "f64", y: "f64", sx: "f64", sy: "f64" });
const SPOTS = list(SPOT, 200);
const FIELD = struct({ pts: SPOTS, cx: "f64", cy: "f64", vign: "f64" });
const STATS = struct({ rms: "f64", geo: "f64" });
const REPORT = struct({
  fields: list(struct({ f: "f64", pts: SPOTS, cx: "f64", cy: "f64", vign: "f64" }), 3),
  stats: list(STATS, 3),
  shift: "f64",
  mtf: list(struct({ field: "f64", dir: "f64", v: list("f64", 41) }), 6),
  diffraction: list("f64", 41),
});
const PROBLEM = struct({ index: "f64", kind: enumOf(["radius", "edge"]), gap: "bool", y: "f64" });
const BUILT = struct({ surf: list(SURFACE, 20), stopI: "f64", rs: "f64", unknown: list("f64", 20) });
const CURVE = struct({ f: "f64", h: "f64", t: "f64", s: "f64", dist: "f64", ok: "bool" });

/** @type {Record<string, { group: "first" | "further", from: string, params: Array<[string, unknown]>, returns: unknown, note: string }>} */
export const entries = {
  indices: { group: "first", from: "geometry.js", params: [["nd", "f64"], ["vd", "f64"]], returns: list("f64", 3), note: "indices(nd, vd): the index at F, d and C." },
  sag: { group: "first", from: "geometry.js", params: [["r", "f64"], ["y", "f64"]], returns: "f64", note: "sag(r, y)." },
  geometryProblems: { group: "first", from: "geometry.js", params: [["surface", list(WRITTEN, 20)]], returns: list(PROBLEM, 40), note: "geometryProblems(surface), without the English: one record per problem, in the original's order. index: the surface's index; kind \"radius\" (the sphere does not reach the edge) or \"edge\" (two surfaces cross); gap: for kind \"edge\", whether the original calls it the air gap (false for kind \"radius\"); y: the height the original names for kind \"edge\" (0 for kind \"radius\"). An absent t is 0 and an absent stop is false." },
  buildSystem: { group: "first", from: "geometry.js", params: [["surface", list(WRITTEN, 20)], ["catalog", list(GLASS, 64)]], returns: BUILT, note: "buildSystem(surface, catalog). The catalog is a list of records with distinct codes, not an object keyed by code. rs is 0. In place of the original's error messages, `unknown` holds the index of each surface whose glass the catalog lacks. glass is as written; t is 0 when absent." },
  firstOrder: { group: "first", from: "paraxial.js", params: [["sys", SYSTEM], ["objDist", "f64"]], returns: FIRST_ORDER, note: "firstOrder(sys, objDist). sys has no `errors`; stopI is -1 when there is no stop." },
  traceRay: { group: "first", from: "trace.js", params: [["sys", SYSTEM], ["w", "f64"], ["ray", RAY], ["upTo", "f64"], ["noClip", "bool"]], returns: TRACE, note: "traceRay(sys, w, ray, upTo, noClip), every argument given. A field the original's result lacks is absent (or null). pts are [z, y] pairs." },
  atPlane: { group: "first", from: "trace.js", params: [["ray", RAY], ["zPlane", "f64"]], returns: list("f64", 2), note: "atPlane(ray, zPlane): [x, y]." },
  aimedRay: { group: "first", from: "trace.js", params: [["sys", SYSTEM], ["w", "f64"], ["cfg", CONFIG], ["px", "f64"], ["py", "f64"]], returns: opt(TRACE), note: "aimedRay(sys, w, cfg, px, py): null when no ray gets there. sys.rs is set." },
  setup: { group: "first", from: "setup.js", params: [["sys", SYSTEM], ["params", PARAMS], ["focus", "f64"]], returns: SETUP, note: "setup(sys, params, focus). The original sets sys.rs and returns an object with a function field `cfg`; this one returns the stop opening as `rs` (sys.rs as given when the lens is not ok), and `cfg` is the entry fieldConfig. `fo` is firstOrder's result." },
  fieldConfig: { group: "first", from: "setup.js", params: [["sys", SYSTEM], ["params", PARAMS], ["focus", "f64"], ["f", "f64"]], returns: CONFIG, note: "what the original's setup(sys, params, focus).cfg(f) returns." },
  sensorSides: { group: "first", from: "setup.js", params: [["diag", "f64"]], returns: struct({ w: "f64", h: "f64" }), note: "sensorSides(diag)." },
  pupilGrid: { group: "first", from: "setup.js", params: [["K", "f64"]], returns: list(list("f64", 2), 127), note: "pupilGrid(K), for K a whole number from 0 to 6." },

  diffractionMtf: { group: "further", from: "spots.js", params: [["nu", "f64"], ["n", "f64"]], returns: "f64", note: "diffractionMtf(nu, n)." },
  mtfCurve: { group: "further", from: "spots.js", params: [["e", list("f64", 200)], ["nuMax", "f64"], ["nEff", "f64"]], returns: list("f64", 41), note: "mtfCurve(e, nuMax, nEff)." },
  spotStats: { group: "further", from: "spots.js", params: [["pts", SPOTS]], returns: STATS, note: "spotStats(pts)." },
  statsAt: { group: "further", from: "spots.js", params: [["pts", SPOTS], ["shift", "f64"]], returns: STATS, note: "statsAt(pts, shift)." },
  bestShift: { group: "further", from: "spots.js", params: [["sets", list(SPOTS, 3)]], returns: "f64", note: "bestShift(sets)." },
  chiefAt: { group: "further", from: "spots.js", params: [["sys", SYSTEM], ["params", PARAMS], ["focus", "f64"], ["f", "f64"]], returns: opt(list("f64", 2)), note: "what the original's chiefAt(S, f) returns, S = setup(sys, params, focus), on the image plane S.zImg. The lens is ok." },
  spotField: { group: "further", from: "spots.js", params: [["sys", SYSTEM], ["params", PARAMS], ["focus", "f64"], ["f", "f64"], ["waves", list("f64", 3)]], returns: FIELD, note: "spotField(S, f, waves) with the default grid, pupilGrid(4); S = setup(sys, params, focus). The lens is ok." },
  spotReport: { group: "further", from: "spots.js", params: [["sys", SYSTEM], ["params", PARAMS], ["focus", "f64"], ["waves", list("f64", 3)], ["nuMax", "f64"]], returns: REPORT, note: "spotReport(S, waves, nuMax); S = setup(sys, params, focus). The lens is ok." },
  fan: { group: "further", from: "fans.js", params: [["sys", SYSTEM], ["params", PARAMS], ["focus", "f64"], ["f", "f64"], ["w", "f64"], ["sagittal", "bool"]], returns: list(list("f64", 2), 41), note: "fan(S, f, w, sagittal); S = setup(sys, params, focus). The lens is ok." },
  lsa: { group: "further", from: "fans.js", params: [["sys", SYSTEM], ["params", PARAMS], ["focus", "f64"], ["w", "f64"]], returns: list(list("f64", 2), 21), note: "lsa(S, w); S = setup(sys, params, focus). The lens is ok." },
  curvature: { group: "further", from: "fans.js", params: [["sys", SYSTEM], ["params", PARAMS], ["focus", "f64"]], returns: list(CURVE, 11), note: "curvature(S); S = setup(sys, params, focus). The lens is ok." },
};
