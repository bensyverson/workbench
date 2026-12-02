import { defineRuntime } from "kit/define";
import { lens } from "./lensbench.grammar.js";
import { buildSystem, geometryProblems, parseCatalog } from "./optics/geometry.js";
import { setup, sensorSides, FIELDS, WAVE_SETS, FORMATS } from "./optics/setup.js";
import { spotReport } from "./optics/spots.js";
import { fan, lsa, curvature } from "./optics/fans.js";
import { surfaceList, gapList, rayList } from "./optics/diagram.js";

const FIELD_FRAC = { axis: 0, mid: 0.7, edge: 1 };
const DEFAULTS = { format: "custom", row: 1, focus: 0, wave: "d", field: "axis", nrays: 7, nuMax: 100, wSpot: 5, wFocal: 3, wTrack: 1 };
const finite = (x) => (Number.isFinite(x) ? x : 0);
const pt = (p) => [finite(p[0]), finite(p[1])];
const deg = (rad) => (rad * 180) / Math.PI;

function catalogList(catalog) {
  return Object.entries(catalog)
    .sort((a, b) => a[0].localeCompare(b[0]))
    .map(([code, g]) => ({ code, name: g.name, nd: g.nd, vd: g.vd }));
}

function compute(record, ctx, ctl, prevBest) {
  const catalog = parseCatalog(ctx.files.glasses);
  const sys = buildSystem(record.surface, catalog);
  const diag = ctl.format === "custom" ? ctx.params.sensor : FORMATS[ctl.format];
  const params = { sensor: diag, fnumber: ctx.params.fnumber, objdist: ctx.params.objdist };
  const S = setup(sys, params, ctl.focus);
  const warnings = [...sys.errors, ...geometryProblems(record.surface).map((p) => p.message)];
  const sides = sensorSides(params.sensor);
  const last = sys.surf[sys.surf.length - 1].z;
  const base = {
    name: record.name, ok: S.ok, error: "",
    efl: 0, bfl: 0, ttl: last, epd: 0, fnum: 0, fnumReq: params.fnumber, widest: false, mag: 0, objDist: S.objDist,
    sensorW: sides.w, sensorH: sides.h, sensorDiag: params.sensor, fovD: 0, fovH: 0, fovV: 0, imgZ: 0, chroma: 0,
    focus: ctl.focus, bestFocus: prevBest, row: Math.min(ctl.row, record.surface.length),
    wave: ctl.wave, field: ctl.field, nrays: ctl.nrays, nuMax: ctl.nuMax, wSpot: ctl.wSpot, wFocal: ctl.wFocal, wTrack: ctl.wTrack,
    surfaces: surfaceList(sys, record.name, catalog), format: ctl.format, gaps: gapList(sys, record.name),
    rays: [], fanT: [], fanS: [], spots: [], fields: [], mtf: [], diffraction: [], lsa: [], curv: [],
    catalog: catalogList(catalog), warnings,
  };
  if (!S.ok) {
    const why = sys.stopI < 0 ? "the lens has no stop" : "the lens has no real focus (afocal or diverging)";
    return { ...base, error: why, warnings: [...warnings, why].slice(0, 24) };
  }
  const waves = WAVE_SETS[ctl.wave];
  const fo = S.fo;
  const v = fo.efl * (1 + Math.abs(fo.mag));
  const rep = spotReport(S, waves, ctl.nuMax);
  const fieldAt = FIELD_FRAC[ctl.field];
  if (S.widest) warnings.push(`f/${params.fnumber} is wider than this lens opens: the stop is fully open at f/${S.fMax.toFixed(2)}`);
  return {
    ...base,
    efl: fo.efl, bfl: S.zImg - last, epd: S.epd, fnum: S.fEff, widest: S.widest, mag: fo.mag,
    fovD: deg(2 * Math.atan(S.half / v)), fovH: deg(2 * Math.atan(sides.w / 2 / v)), fovV: deg(2 * Math.atan(sides.h / 2 / v)),
    imgZ: S.zImg, chroma: fo.imgZ[0] - fo.imgZ[2],
    bestFocus: ctl.focus + finite(rep.shift),
    rays: rayList(S, waves, ctl.nrays),
    fanT: waves.map((w) => ({ wave: w, pts: fan(S, fieldAt, w, false).map(pt) })),
    fanS: waves.map((w) => ({ wave: w, pts: fan(S, fieldAt, w, true).map(pt) })),
    spots: rep.fields.flatMap((x, fi) => x.pts.map((p) => ({ field: fi, wave: p.w, x: p.x, y: p.y }))),
    fields: rep.fields.map((x, fi) => ({
      frac: FIELDS[fi], deg: deg(Math.atan(FIELDS[fi] * S.half / v)), h: FIELDS[fi] * S.half,
      rms: rep.stats[fi].rms, geo: rep.stats[fi].geo, vign: x.vign, airy: 1.22 * 0.5876 * S.fEff,
    })),
    mtf: rep.mtf, diffraction: rep.diffraction,
    lsa: waves.map((w) => ({ wave: w, pts: lsa(S, w).map(pt) })),
    curv: curvature(S),
    warnings: warnings.slice(0, 24),
  };
}

export const lensRuntime = defineRuntime(lens, {
  clock: () => ({ demand: true }),
  init: (record, ctx) => compute(record, ctx, DEFAULTS, 0),
  step(state, { record, inputs, params, files }) {
    const ctl = { format: state.format, row: state.row, focus: state.focus, wave: state.wave, field: state.field, nrays: state.nrays, nuMax: state.nuMax, wSpot: state.wSpot, wFocal: state.wFocal, wTrack: state.wTrack };
    for (const e of inputs.format) ctl.format = e.value;
    for (const e of inputs.row) ctl.row = Math.round(e.value);
    for (const e of inputs.focus) ctl.focus = e.value;
    for (const e of inputs.autofocus) if (e.best) ctl.focus = state.bestFocus;
    for (const e of inputs.wave) ctl.wave = e.value;
    for (const e of inputs.field) ctl.field = e.value;
    for (const e of inputs.rays) ctl.nrays = Math.round(e.value);
    for (const e of inputs.mtfmax) ctl.nuMax = e.value;
    for (const e of inputs.wspot) ctl.wSpot = e.value;
    for (const e of inputs.wfocal) ctl.wFocal = e.value;
    for (const e of inputs.wtrack) ctl.wTrack = e.value;
    return compute(record, { params, files }, ctl, state.bestFocus);
  },
  events: { in: { format: 4, row: 4, focus: 4, autofocus: 4, wave: 4, field: 4, rays: 4, mtfmax: 4, wspot: 4, wfocal: 4, wtrack: 4 }, out: {} },
});
