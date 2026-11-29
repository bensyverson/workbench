import { defineRuntime } from "kit/define";
import { filmcam } from "./filmcam.grammar.js";
import { prescription, trace, pupilBox } from "./optics.js";
import { rgbOf } from "./colour.js";

const LIGHT_GRID = 200;      // a point light: LIGHT_GRID^2 rays over its pupil box
const DISC_POINTS = 256;     // a disc: this many points on it,
const DISC_GRID = 28;        // each with DISC_GRID^2 rays
const GAMMA = 1 / 2.2;

function sourcesOf(record) {
  return [
    ...Object.values(record.light ?? {}).map((s) => ({ ...s, radius: 0 })),
    ...Object.values(record.disc ?? {}),
  ];
}

// Adds one source's light to the film and to the colour sums.
function expose(source, lens, film, sums, colors, count) {
  const surfaces = prescription(lens, source.wavelength);
  const last = surfaces[surfaces.length - 1];
  const filmZ = last.z + film.behind;
  const { x, y, radius } = source, z = -source.distance;
  const disc = radius > 0;
  const probes = [[x, y, z]];
  if (disc) for (let k = 0; k < 8; k++) probes.push([x + radius * Math.cos(k * Math.PI / 4), y + radius * Math.sin(k * Math.PI / 4), z]);
  const box = pupilBox(surfaces, filmZ, probes);
  if (box === null) return;
  const points = disc ? DISC_POINTS : 1, grid = disc ? DISC_GRID : LIGHT_GRID;
  const du = (box.x1 - box.x0) / grid, dv = (box.y1 - box.y0) / grid;
  const unit = (source.power ?? 1) * 1e6 * du * dv / (4 * Math.PI) / points;
  const rgb = rgbOf(source.wavelength);
  const hit = [0, 0];
  for (let p = 0; p < points; p++) {
    // Points spread evenly over the disc (a sunflower spiral).
    const rr = disc ? radius * Math.sqrt((p + 0.5) / points) : 0, a = p * Math.PI * (3 - Math.sqrt(5));
    const sx = x + rr * Math.cos(a), sy = y + rr * Math.sin(a);
    for (let i = 0; i < grid; i++) {
      for (let j = 0; j < grid; j++) {
        const u = box.x0 + (i + 0.5) * du, v = box.y0 + (j + 0.5) * dv;
        const r = Math.hypot(u - sx, v - sy, z);
        const dx = (u - sx) / r, dy = (v - sy) / r, dz = -z / r;
        count.traced += 1;
        if (!trace(surfaces, filmZ, sx, sy, z, dx, dy, dz, hit)) continue;
        const col = Math.floor((hit[0] / film.width + 0.5) * film.cols);
        const row = Math.floor((hit[1] / film.height + 0.5) * film.rows);
        if (!(col >= 0 && col < film.cols && row >= 0 && row < film.rows)) continue;
        count.landed += 1;
        // A point source's light through the patch du*dv of the plane z = 0: its solid angle.
        const energy = unit * dz / (r * r);
        const at = row * film.cols + col;
        sums[at] += energy;
        for (let c = 0; c < 3; c++) colors[3 * at + c] += energy * rgb[c];
      }
    }
  }
}

function photograph(record, lens, key) {
  const film = record.film;
  const cells = film.cols * film.rows;
  const sums = new Array(cells).fill(0), colors = new Array(3 * cells).fill(0);
  const count = { traced: 0, landed: 0 };
  const sources = sourcesOf(record);
  if (lens.length > 0) for (const source of sources) expose(source, lens, film, sums, colors, count);

  // The picture: scaled so the brightest channel of the brightest cell is full, then gamma encoded.
  let peak = 0;
  for (const c of colors) peak = Math.max(peak, c);
  const hex = (c) => Math.round(255 * (peak > 0 ? Math.pow(c / peak, GAMMA) : 0)).toString(16).padStart(2, "0");
  const pixels = sums.map((_, i) => "#" + hex(colors[3 * i]) + hex(colors[3 * i + 1]) + hex(colors[3 * i + 2]));

  const status = lens.length === 0 ? "no lens: wire one into this camera"
    : count.landed === 0 ? "no light reaches the film"
    : `${sources.length} source(s) through ${lens.length} surfaces, film ${film.behind} mm behind the lens`;
  return {
    film: sums, pixels, cols: film.cols, rows: film.rows, width: film.width, height: film.height,
    traced: count.traced, landed: count.landed, status, key,
  };
}

export const filmcamRuntime = defineRuntime(filmcam, {
  // A frame clock, not demand: a run of demand parts only makes no instant until an outside input arrives, so a
  // demand camera would never read its lens. A step with the same lens returns the state it was handed.
  clock: () => ({ frame: true }),
  init: (record) => photograph(record, [], ""),
  step: (state, { record, inputs }) => {
    const key = JSON.stringify(inputs.lens);
    return key === state.key ? state : photograph(record, inputs.lens, key);
  },
  events: {},
});
