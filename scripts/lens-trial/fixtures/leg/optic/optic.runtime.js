import { defineRuntime } from "kit/define";
import { optic } from "./optic.grammar.js";

// The reference trace: paraxial (y-nu) for the EFL and BFL, and three paraxial rays drawn for the field and the
// f-number the Controls set. The glass table is the prescriptions' own.
const GLASS = { "642480": 1.64238, "623569": 1.62306, "576412": 1.57566, "673322": 1.6727, "619605": 1.6185, "671473": 1.6711, "465657": 1.4645, "689312": 1.689, "565558": 1.5647 };

/** @param {any} record @param {number} field @param {number} fnum */
function traced(record, field, fnum) {
  const calls = record.surface ?? [];
  let z = 0;
  const surfaces = calls.map((/** @type {any} */ c, /** @type {number} */ i) => {
    const sf = { z, semi: c.semi, radius: `arg.${record.name}.surface#${i}:0.radius` };
    z += c.thickness;
    return sf;
  });
  /** @param {number} y @param {number} u */
  const ray = (y, u) => {
    let n = 1, nu = u, at = 0;
    const pts = [[-5, y - 5 * u]];
    for (const c of calls) {
      pts.push([at, y]);
      const n2 = c.glass === "air" ? 1 : (/** @type {any} */ (GLASS))[c.glass] ?? 1.5;
      nu = nu - (c.radius === 0 ? 0 : (y * (n2 - n)) / c.radius);
      n = n2;
      y = y + (c.thickness * nu) / n;
      at += c.thickness;
    }
    return { y, nu, pts, at };
  };
  const unit = ray(1, 0);
  const efl = -1 / unit.nu, bfl = -unit.y / unit.nu;
  const h = efl / fnum / 2, u = Math.tan((field * Math.PI) / 180);
  const rays = [ray(h, 0), ray(-h, 0), ray(0, u)].map((r) => ({ points: [...r.pts, [r.at + bfl, r.y + bfl * r.nu]] }));
  return { efl, bfl, field, fnum, surfaces, rays };
}

export const opticRuntime = defineRuntime(optic, {
  clock: () => ({ tick: 1 / 10 }),
  events: { in: { field: 4, aperture: 4 } },
  init: (record) => traced(record, 10, 2),
  step: (s, { record, inputs }) => {
    let field = s.field, fnum = s.fnum;
    for (const r of inputs.field) field = r.value;
    for (const r of inputs.aperture) fnum = r.value;
    return field === s.field && fnum === s.fnum ? s : traced(record, field, fnum);
  },
});
