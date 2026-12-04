import { list, struct, opt } from "kit/define";

// The declared TRACE has optional keys. A helper's result type is inferred from its returns, and returns that write
// different sets of keys make a union, which the declared struct refuses. The nearest shape Bench can build is the same
// struct with every key written and the missing ones null (the task counts an absent field and null as the same).
const TRACE = struct({ ok: "bool", blocked: "bool", pts: list(list("f64", 2), 21), at: opt("f64"), x: opt("f64"), y: opt("f64"), z: opt("f64"), dx: opt("f64"), dy: opt("f64"), dz: opt("f64") });
const SURFACE = struct({ z: "f64", r: "f64", c: "f64", semi: "f64", n: list("f64", 3), nd: "f64", vd: "f64", stop: "bool", glass: "str", t: "f64" });
const SYSTEM = struct({ surf: list(SURFACE, 20), stopI: "f64", rs: "f64" });
const RAY = struct({ x: "f64", y: "f64", z: "f64", dx: "f64", dy: "f64", dz: "f64" });
const CONFIG = struct({ dist: "f64", theta: "f64", height: "f64" });
const why = "TRACE's optional keys cannot be produced by a helper whose returns differ; every key is written, null where the original lacks it";

const PARAMS = struct({ sensor: "f64", fnumber: "f64", objdist: "f64" });
const SPOT = struct({ w: "f64", x: "f64", y: "f64", sx: "f64", sy: "f64" });
const RFIELD = struct({ f: "f64", pts: list(SPOT, 200), cx: "f64", cy: "f64", vign: "f64" });
const STATS = struct({ rms: "f64", geo: "f64" });
const CURVE = struct({ field: "f64", dir: "f64", v: list("f64", 41) });
const REPORT = struct({
  fields: struct({ a: RFIELD, b: RFIELD, c: RFIELD }),
  stats: list(STATS, 3),
  shift: "f64",
  mtf: struct({ m0: CURVE, m1: CURVE, m2: CURVE, m3: CURVE, m4: CURVE, m5: CURVE }),
  diffraction: list("f64", 41),
});

export default {
  spotReport: {
    why: "a list built at run time (a field's spots, an MTF curve) is refused inside an item of a result list; it is accepted in a record field, so the 3 fields and 6 curves are record fields",
    params: [["sys", SYSTEM], ["params", PARAMS], ["focus", "f64"], ["waves", list("f64", 3)], ["nuMax", "f64"]],
    returns: REPORT,
    calls: "spotReportRecords",
    result: (r) => ({ ...r, fields: [r.fields.a, r.fields.b, r.fields.c], mtf: [r.mtf.m0, r.mtf.m1, r.mtf.m2, r.mtf.m3, r.mtf.m4, r.mtf.m5] }),
  },
  traceRay: { why, params: [["sys", SYSTEM], ["w", "f64"], ["ray", RAY], ["upTo", "f64"], ["noClip", "bool"]], returns: TRACE },
  aimedRay: {
    why: why + ". Also opt(a record holding a list built at run time) is refused as a result, so the optional is a flag beside the record",
    params: [["sys", SYSTEM], ["w", "f64"], ["cfg", CONFIG], ["px", "f64"], ["py", "f64"]],
    returns: struct({ found: "bool", trace: TRACE }),
    calls: "aimedRayFound",
    result: (r) => (r.found ? r.trace : null),
  },
};
