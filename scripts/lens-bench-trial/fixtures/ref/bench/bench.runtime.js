import { defineRuntime } from "kit/define";
import { bench } from "./bench.grammar.js";
import { indices, paraxial, realRay } from "./trace.js";

const PUPIL = 21;

/** The whole state for a record, the catalog, a sensor size and an f-number. @param {any} record @param {any} files @param {number} sensor @param {number} fnum */
function traced(record, files, sensor, fnum) {
  const calls = record.surface ?? [];
  const n = indices(calls, files.glasses.glasses);
  const { efl, bfl } = paraxial(calls, n);
  let z = 0;
  const surfaces = calls.map((/** @type {any} */ c, /** @type {number} */ i) => {
    const sf = { z, semi: c.semi, radius: `arg.${record.name}.surface#${i}:0.radius` };
    z += c.thickness;
    return sf;
  });
  const zImage = z - calls.at(-1).thickness + bfl;
  const hMax = efl / fnum / 2, theta = Math.atan(sensor / 2 / efl);
  /** @param {number} h @param {number} u */
  const fan = (h, u) => realRay(calls, n, h, u, zImage);
  const rays = [-1, 0, 1].flatMap((f) => [fan(f * hMax, 0), fan(f * hMax * 0.5, theta)])
    .filter((r) => r !== null).map((r) => ({ points: /** @type {number[][]} */ (r) }));
  const chief = fan(0, theta)?.at(-1)?.[1] ?? 0;
  /** @param {number} u @param {number} ref */
  const curve = (u, ref) => Array.from({ length: PUPIL }, (_, i) => {
    const p = (2 * i) / (PUPIL - 1) - 1;
    const r = fan(p * hMax, u);
    return { p, e: r ? r.at(-1)[1] - ref : 0 };
  });
  return { efl, bfl, fnum, sensor, surfaces, stopAt: record.stop?.[0]?.index ?? 0, rays, fanAxis: curve(0, 0), fanField: curve(theta, chief) };
}

export const benchRuntime = defineRuntime(bench, {
  clock: () => ({ tick: 1 / 10 }),
  events: { in: { aperture: 4 } },
  init: (record, ctx) => traced(record, ctx.files, ctx.params.sensor ?? 43.3, 2),
  step: (s, { record, inputs, files, params }) => {
    let fnum = s.fnum;
    for (const r of inputs.aperture) fnum = r.value;
    const sensor = params.sensor ?? s.sensor;
    return fnum === s.fnum && sensor === s.sensor ? s : traced(record, files, sensor, fnum);
  },
});
