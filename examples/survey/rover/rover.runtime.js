import { defineRuntime } from "kit/define";
import { rover } from "./rover.grammar.js";

// One step: the rover drives the way its buttons point, at the param `speed` in meters a second (SPEED for a Program
// that declares none), and stops at the field's edges. It leaves a trail point every TRAIL_EVERY meters.

const SPEED = 30;
const TRAIL_EVERY = 4;
const TRAIL_MAX = 48;
const RELEASED = { up: false, down: false, left: false, right: false };
const clamp = (n, lo, hi) => Math.min(hi, Math.max(lo, n));

export const roverRuntime = defineRuntime(rover, {
  clock: () => ({ tick: 1 / 30 }),
  init: (record) => {
    const { width, height } = record.field;
    const x = clamp(record.start.at[0], 0, width), y = clamp(record.start.at[1], 0, height);
    return { x, y, heading: 90, driven: 0, width, height, drive: RELEASED, trail: [{ x, y }] };
  },
  step(state, { dt, inputs, params }) {
    // the buttons are held from the last record until the next; one pressed in any record of this step counts for
    // it, so a tap shorter than the tick moves once instead of being cancelled by its own release
    const last = inputs.drive.length ? inputs.drive[inputs.drive.length - 1] : state.drive;
    const held = (b) => last[b] || inputs.drive.some((r) => r[b]);
    const dx = (held("right") ? 1 : 0) - (held("left") ? 1 : 0), dy = (held("down") ? 1 : 0) - (held("up") ? 1 : 0);
    const drive = { up: last.up, down: last.down, left: last.left, right: last.right };
    if (dx === 0 && dy === 0) return { ...state, drive };
    const step = ((params.speed ?? SPEED) * dt) / Math.hypot(dx, dy);
    const x = clamp(state.x + dx * step, 0, state.width), y = clamp(state.y + dy * step, 0, state.height);
    const tail = state.trail[state.trail.length - 1];
    const trail = Math.hypot(x - tail.x, y - tail.y) >= TRAIL_EVERY ? [...state.trail, { x, y }].slice(-TRAIL_MAX) : state.trail;
    return { ...state, x, y, heading: (Math.atan2(dx, -dy) * 180) / Math.PI, driven: state.driven + Math.hypot(x - state.x, y - state.y), drive, trail };
  },
  events: { in: { drive: 16 } },
});
