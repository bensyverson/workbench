import { defineRuntime } from "kit/define";
import { scene } from "./scene.grammar.js";
import { camera, photograph, depthAt, WIDE, HIGH } from "./optics.js";

const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
const LIMITS = { x: [-3, 3], y: [0, 2], z: [0.4, 7.8], size: [0.02, 1] };
const MAP_DEPTH = 8;

const declared = (record) => Object.entries(record.shape ?? {}).map(([id, s]) => ({ id, ...s }));

function develop(s) {
  const cam = camera(s.lens, s.eye);
  const { near, far } = cam.limits();
  return {
    ...s,
    rows: photograph(s.shapes, s.lens, s.eye, s.backdrop),
    near,
    far,
    across: (WIDE * s.lens.focus) / cam.scale,
    info: s.shapes.map((o) => ({ id: o.id, blur: cam.blur(o.z) })),
  };
}

const sameLens = (a, b) => a.focal === b.focal && a.aperture === b.aperture && a.focus === b.focus && a.sensor === b.sensor;

export const sceneRuntime = defineRuntime(scene, {
  clock: () => ({ frame: true }),
  init: (record) => develop({
    shapes: declared(record),
    eye: record.room.eye,
    backdrop: record.room.backdrop,
    lens: { focal: 70, aperture: 1.4, focus: 1.5, sensor: 36 },
    selected: Object.keys(record.shape ?? {})[0] ?? "",
    drag: null,
    mark: null,
  }),
  step(state, { record, inputs, events }) {
    let { shapes, selected, drag, mark } = state;
    let redraw = false;
    let touched = false;
    const lens = { focal: inputs.lens.focal, aperture: inputs.lens.aperture, focus: inputs.lens.focus, sensor: inputs.lens.sensor };
    const find = (id) => shapes.find((o) => o.id === id);
    const change = (id, patch) => {
      shapes = shapes.map((o) => (o.id === id ? { ...o, ...patch } : o));
      redraw = true;
    };
    for (const r of inputs.reset) {
      if (!r.go) continue;
      shapes = declared(record);
      drag = null;
      mark = null;
      redraw = true;
    }
    for (const r of inputs.select) {
      if (!find(r.id)) continue;
      selected = r.id;
      touched = true;
    }
    for (const r of inputs.move) {
      const o = find(r.id);
      if (!o) continue;
      selected = r.id;
      touched = true;
      if (r.phase === "cancel" || r.phase === "outside") {
        if (drag && drag.id === r.id) change(r.id, { x: drag.x, z: drag.z });
        drag = null;
        continue;
      }
      if (r.phase === "preview" && !(drag && drag.id === r.id)) drag = { id: r.id, x: o.x, z: o.z };
      change(r.id, { x: clamp(r.to[0], ...LIMITS.x), z: clamp(MAP_DEPTH - r.to[1], ...LIMITS.z) });
      if (r.phase === "commit") drag = null;
    }
    for (const r of inputs.edit) {
      if (!find(r.id)) continue;
      selected = r.id;
      change(r.id, { [r.prop]: clamp(r.value, ...LIMITS[r.prop]) });
    }
    for (const r of inputs.ask) {
      const o = find(r.id);
      if (!o) continue;
      selected = r.id;
      mark = null;
      touched = true;
      events.focusRequest.push({ distance: o.z });
    }
    for (const r of inputs.tap) {
      const u = clamp(r.x, 0, WIDE);
      const v = clamp(r.y, 0, HIGH);
      mark = { x: u, y: v };
      touched = true;
      events.focusRequest.push({ distance: depthAt(shapes, lens, state.eye, state.backdrop, u, v) });
    }
    if (!sameLens(lens, state.lens)) {
      // a new framing leaves an old tap mark pointing at something else
      if (lens.focal !== state.lens.focal || lens.sensor !== state.lens.sensor) mark = null;
      redraw = true;
    }
    if (!redraw && !touched) return state;
    const next = { ...state, shapes, selected, drag, mark, lens };
    return redraw ? develop(next) : next;
  },
  events: { in: { move: 8, select: 8, edit: 16, ask: 2, tap: 2, reset: 2 }, out: { focusRequest: 4 } },
});
