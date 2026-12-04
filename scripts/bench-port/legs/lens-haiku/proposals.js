import { list, struct, opt, enumOf } from "kit/define";

// Bench types a struct's optional field as its plain type (`s.t ?? 0` and `s.t == null` are refused), and a return that
// leaves a key out is a union of record shapes that the declared type does not join. So where the original's record has
// optional keys, the proposal takes them as opt() on input and as flags with a plain value on output, and an adapter
// puts the keys back: it reshapes, and computes nothing.
const WRITTEN_OPT = struct({ radius: "f64", t: opt("f64"), glass: "str", size: "f64", stop: opt("bool") });
const SURFACE = struct({ z: "f64", r: "f64", c: "f64", semi: "f64", n: list("f64", 3), nd: "f64", vd: "f64", stop: "bool", glass: "str", t: "f64" });
const SYSTEM = struct({ surf: list(SURFACE, 20), stopI: "f64", rs: "f64" });
const RAY = struct({ x: "f64", y: "f64", z: "f64", dx: "f64", dy: "f64", dz: "f64" });
const CONFIG = struct({ dist: "f64", theta: "f64", height: "f64" });
const PARAMS = struct({ sensor: "f64", fnumber: "f64", objdist: "f64" });
const SPOT = struct({ w: "f64", x: "f64", y: "f64", sx: "f64", sy: "f64" });
const FIELD = struct({ pts: list(SPOT, 200), cx: "f64", cy: "f64", vign: "f64" });
const TRACE = struct(
  { ok: "bool", blocked: "bool", pts: list(list("f64", 2), 21), at: "f64", x: "f64", y: "f64", z: "f64", dx: "f64", dy: "f64", dz: "f64" },
  { optional: ["at", "x", "y", "z", "dx", "dy", "dz"] },
);
const TRACE_FLAT = struct({ ok: "bool", blocked: "bool", pts: list(list("f64", 2), 21), hasAt: "bool", at: "f64", hasEnd: "bool", x: "f64", y: "f64", z: "f64", dx: "f64", dy: "f64", dz: "f64" });
const AIMED_FLAT = struct({ found: "bool", ray: TRACE_FLAT });
const STATS = struct({ rms: "f64", geo: "f64" });
const FIELD_R = struct({ f: "f64", pts: list(SPOT, 200), cx: "f64", cy: "f64", vign: "f64" });
const SPOT_REPORT_FLAT = struct({
  f0: FIELD_R, f1: FIELD_R, f2: FIELD_R,
  stats: list(STATS, 3),
  shift: "f64",
  m00: list("f64", 41), m01: list("f64", 41), m10: list("f64", 41), m11: list("f64", 41), m20: list("f64", 41), m21: list("f64", 41),
  diffraction: list("f64", 41),
});

// The trace as the declared record: `at` when the ray stopped on a surface, the end of the ray when it reached the end.
const asTrace = (r) => ({ ok: r.ok, blocked: r.blocked, pts: r.pts, ...(r.hasAt ? { at: r.at } : {}), ...(r.hasEnd ? { x: r.x, y: r.y, z: r.z, dx: r.dx, dy: r.dy, dz: r.dz } : {}) });

export default {
  geometryProblems: {
    why: "A written surface's optional t and stop are typed as plain f64 and bool, so their absence cannot be read (?? and == null are refused). opt() says what the record means.",
    params: [["surface", list(WRITTEN_OPT, 20)]],
    returns: list(struct({ index: "f64", kind: enumOf(["radius", "edge"]), gap: "bool", y: "f64" }), 40),
  },
  buildSystem: {
    why: "The same optional t and stop of a written surface (see geometryProblems), so the absent field reads as its default.",
    params: [["surface", list(WRITTEN_OPT, 20)], ["catalog", list(struct({ code: "str", nd: "f64", vd: "f64" }), 64)]],
    returns: struct({ surf: list(SURFACE, 20), stopI: "f64", rs: "f64", unknown: list("f64", 20) }),
  },
  traceRay: {
    why: "A trace's optional keys (at, and the end point x..dz) are present on different paths. Bench gives each return its own record shape, which the declared type does not join. TRACE_FLAT has one shape, with hasAt and hasEnd saying which keys the original carries.",
    params: [["sys", SYSTEM], ["w", "f64"], ["ray", RAY], ["upTo", "f64"], ["noClip", "bool"]],
    returns: TRACE_FLAT,
    result: asTrace,
  },
  aimedRay: {
    why: "The same flat trace; found says whether the original returns a trace or null.",
    params: [["sys", SYSTEM], ["w", "f64"], ["cfg", CONFIG], ["px", "f64"], ["py", "f64"]],
    returns: AIMED_FLAT,
    result: (r) => (r.found ? asTrace(r.ray) : null),
  },
  spotReport: {
    why: "A growable list cannot sit in a list's item (the docs: growable lists cross record fields, not a list's items), so the three fields and six MTF curves are record fields here, and the adapter builds the declared lists.",
    params: [["sys", SYSTEM], ["params", PARAMS], ["focus", "f64"], ["waves", list("f64", 3)], ["nuMax", "f64"]],
    returns: SPOT_REPORT_FLAT,
    result: (r) => ({
      fields: [r.f0, r.f1, r.f2],
      stats: r.stats,
      shift: r.shift,
      mtf: [
        { field: r.f0.f, dir: 0, v: r.m00 }, { field: r.f0.f, dir: 1, v: r.m01 },
        { field: r.f1.f, dir: 0, v: r.m10 }, { field: r.f1.f, dir: 1, v: r.m11 },
        { field: r.f2.f, dir: 0, v: r.m20 }, { field: r.f2.f, dir: 1, v: r.m21 },
      ],
      diffraction: r.diffraction,
    }),
  },
};
