import { defineRuntime } from "kit/define";
import { lens } from "./lens.grammar.js";

const STOPS = [1.2, 1.4, 2, 2.8, 4, 5.6, 8, 11, 16, 22];
const LIMITS = { focal: [18, 200], aperture: [1.2, 22], focus: [0.4, 30], sensor: [4, 44] };
const clamp = (v, [lo, hi]) => Math.min(hi, Math.max(lo, v));
const toPos = (v, [lo, hi]) => clamp(Math.log(v / lo) / Math.log(hi / lo), [0, 1]);
const fromPos = (p, [lo, hi]) => lo * (hi / lo) ** clamp(p, [0, 1]);

function derive(data) {
  const { focal, aperture, sensor } = data;
  // circle of confusion for a print: sensor width / 1200
  const coc = sensor / 1200;
  return {
    data,
    focalPos: toPos(focal, LIMITS.focal),
    focusPos: toPos(data.focus, LIMITS.focus),
    angle: (2 * Math.atan(sensor / (2 * focal)) * 180) / Math.PI,
    pupil: focal / aperture,
    hyperfocal: ((focal * focal) / (aperture * coc) + focal) / 1000,
  };
}

const idle = { nearer: false, farther: false, wider: false, narrower: false, zoomIn: false, zoomOut: false };

function stepStop(aperture, dir) {
  if (dir > 0) return STOPS.find((s) => s > aperture + 0.01) ?? STOPS[STOPS.length - 1];
  return [...STOPS].reverse().find((s) => s < aperture - 0.01) ?? STOPS[0];
}

export const lensRuntime = defineRuntime(lens, {
  clock: () => ({ frame: true }),
  init: (record) => {
    const presets = Object.entries(record.preset ?? {}).map(([id, p]) => ({ id, ...p }));
    return { ...derive({ ...record.start }), preset: "", presets, held: { ...idle } };
  },
  step(state, { dt, inputs }) {
    let data = { ...state.data };
    let preset = state.preset;
    let held = state.held;
    let changed = false;
    const set = (key, v) => {
      data[key] = clamp(v, LIMITS[key]);
      preset = "";
      changed = true;
    };
    for (const r of inputs.choose) {
      const found = state.presets.find((p) => p.id === r.preset);
      if (!found) continue;
      data = { focal: found.focal, aperture: found.aperture, focus: found.focus, sensor: found.sensor };
      preset = found.id;
      changed = true;
    }
    for (const r of inputs.adjust) {
      if (r.what === "focalPos") set("focal", Math.round(fromPos(r.value, LIMITS.focal)));
      else if (r.what === "focusPos") set("focus", fromPos(r.value, LIMITS.focus));
      else set(r.what, r.value);
    }
    for (const r of inputs.focusOn) set("focus", r.distance);
    for (const r of inputs.nudge) {
      if (r.wider && !held.wider) set("aperture", stepStop(data.aperture, -1));
      if (r.narrower && !held.narrower) set("aperture", stepStop(data.aperture, 1));
      held = { nearer: r.nearer, farther: r.farther, wider: r.wider, narrower: r.narrower, zoomIn: r.zoomIn, zoomOut: r.zoomOut };
      changed = true;
    }
    const rack = (held.farther ? 1 : 0) - (held.nearer ? 1 : 0);
    if (rack) set("focus", data.focus * Math.exp(rack * dt * 0.9));
    const zoom = (held.zoomIn ? 1 : 0) - (held.zoomOut ? 1 : 0);
    if (zoom) set("focal", data.focal * Math.exp(zoom * dt * 0.8));
    if (!changed) return state;
    return { ...derive(data), preset, presets: state.presets, held };
  },
  events: { in: { focusOn: 8, adjust: 16, choose: 4, nudge: 8 } },
});
