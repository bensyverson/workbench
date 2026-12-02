import { defineRuntime } from "kit/define";
import { lens } from "./lensbench.grammar.js";
import { solve, catalogOf } from "./trace.js";

const pt = (p) => [p[0], p[1]];

function compute(record, ctx, ctl, nrays, chart) {
  const params = {};
  for (const k of Object.keys(record.params ?? {})) params[k] = ctx.params[k];
  const r = solve(record.surface, catalogOf(ctx.files), params, ctl, nrays, 20);
  return {
    name: record.name,
    sensor: params.sensor ?? 0,
    fieldDeg: r.fieldDeg,
    fnum: r.fEff,
    ctl,
    nrays,
    chart,
    efl: r.efl,
    bfl: r.bfl,
    imageZ: r.imageZ,
    imageHalf: r.imageHalf,
    hmax: r.hmax,
    ymax: r.ymax,
    stopScale: r.stopScale,
    surfaces: r.surfaces.map((s, i) => {
      const y = -0.6 * s.semi;
      const sag = s.r === 0 ? 0 : s.r - Math.sign(s.r) * Math.sqrt(Math.max(0, s.r * s.r - y * y));
      return { z: s.z, r: s.r, semi: s.semi, nd: s.nd, vd: s.vd, stop: s.stop, glass: s.glass, stopSemi: s.stopSemi, hx: s.z + sag, hy: y, target: `arg.${record.name}.surface#${i}:0.radius` };
    }),
    rays: r.rays.map((x) => ({ field: x.field, clipped: x.clipped, pts: x.pts.map(pt) })),
    fanAxial: r.fanAxial.map(pt),
    fanField: r.fanField.map(pt),
    error: r.error,
  };
}

export const lensRuntime = defineRuntime(lens, {
  clock: () => ({ demand: true }),
  init: (record, ctx) => compute(record, ctx, 0, 7, "both"),
  step(state, { record, inputs, params, files }) {
    let ctl = state.ctl;
    let nrays = state.nrays;
    let chart = state.chart;
    for (const e of inputs.aperture) ctl = e.value;
    for (const e of inputs.rays) nrays = Math.round(e.value);
    for (const e of inputs.chart) chart = e.value;
    return compute(record, { params, files }, ctl, nrays, chart);
  },
  events: { in: { aperture: 4, rays: 4, chart: 4 }, out: {} },
});
