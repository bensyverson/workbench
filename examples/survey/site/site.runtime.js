import { defineRuntime } from "kit/define";
import { site } from "./site.grammar.js";

// One step: each sample not yet taken that lies within reach of a probe is taken (by the first probe declared that
// reaches it, since the probes are read in declaration order), and one record is pushed for it
// (at most MAX_TAKEN a step; the rest wait for the next). The reach is the param `reach`, in meters, or REACH for a
// Program that declares none.

const REACH = 6;
const MAX_TAKEN = 4;
const MAX_SAMPLES = 64;

/** The samples a record declares: its own, then its grid's, row by row. */
const samplesOf = (record) => {
  const { width, height } = record.size;
  const own = (record.sample ?? []).map((x) => ({ x: x.at[0], y: x.at[1], worth: x.worth, taken: false }));
  const grid = [];
  const { rows = 0, cols = 0 } = record.grid ?? {};
  for (let r = 0; r < rows; r++) for (let c = 0; c < cols; c++) grid.push({ x: ((c + 1) * width) / (cols + 1), y: ((r + 1) * height) / (rows + 1), worth: 1, taken: false });
  return [...own, ...grid].slice(0, MAX_SAMPLES);
};

export const siteRuntime = defineRuntime(site, {
  clock: () => ({ tick: 1 / 30 }),
  init: (record) => {
    const samples = samplesOf(record);
    return { width: record.size.width, height: record.size.height, left: samples.length, samples };
  },
  step(state, { inputs, events, params }) {
    const probes = Object.values(inputs.probe);
    const reach = params.reach ?? REACH;
    let pushed = 0;
    const samples = state.samples.map((x) => {
      if (x.taken || pushed === MAX_TAKEN || !probes.some(([px, py]) => Math.hypot(x.x - px, x.y - py) <= reach)) return x;
      pushed += 1;
      events.taken.push({ at: [x.x, x.y], worth: x.worth });
      return { ...x, taken: true };
    });
    return pushed === 0 ? state : { ...state, samples, left: state.left - pushed };
  },
  events: { out: { taken: MAX_TAKEN } },
});
