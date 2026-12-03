import { defineRuntime } from "kit/define";
import { bounce } from "./bounce.grammar.js";

const TICK = 1 / 120;
const MAX_BALLS = 24;
const MAX_NOTES = 40;
const TOP_SPEED = 220;
const QUIET = 12;        // slower impacts are resting contact, not notes
const REST = 0.07;       // seconds a shape stays silent after sounding

const declaredBall = (key, d, id) => ({ id, key, kind: d.kind, pos: [d.at[0], d.at[1]], vel: [d.vel[0], d.vel[1]], r: d.size, pitch: d.pitch, flash: 0, cool: 0 });

const pegsOf = (record, old) => Object.entries(record.peg ?? {}).map(([name, d], n) => ({
  name, x: d.at[0], y: d.at[1], r: d.size, pitch: d.pitch,
  flash: old.find((p) => p.name === name)?.flash ?? 0,
  address: `arg.${record.name}.peg#${n}:1.at`,
}));

// Declared shapes follow the text: new ones appear, deleted ones leave.
function reconcile(record, balls, gone, nextId) {
  const declared = record.ball ?? {};
  const kept = balls.filter((b) => b.key === "" || b.key in declared).map((b) => {
    if (b.key === "") return b;
    const d = declared[b.key];
    return { ...b, kind: d.kind, r: d.size, pitch: d.pitch };
  });
  let id = nextId;
  for (const [key, d] of Object.entries(declared)) {
    if (!gone.includes(key) && !kept.some((b) => b.key === key)) kept.push(declaredBall(key, d, id++));
  }
  return { balls: kept, nextId: id };
}

const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));

export const bounceRuntime = defineRuntime(bounce, {
  clock: () => ({ tick: TICK }),
  init: (record) => {
    const start = reconcile(record, [], [], 1);
    return { balls: start.balls, pegs: pegsOf(record, []), gone: [], aim: null, nextKind: "circle", nextPitch: 72, nextId: start.nextId, hits: 0 };
  },
  step(state, { dt, record, inputs, events, globals }) {
    const gravity = globals.$.gravity;   // record.params keeps the built value
    const restitution = globals.$.bounce;
    let { nextKind, nextPitch, aim, hits } = state;
    let gone = [...state.gone];
    let balls = state.balls.map((b) => ({ ...b }));
    let nextId = state.nextId;

    for (const r of inputs.shape) nextKind = r.value;
    for (const r of inputs.pitch) nextPitch = Math.round(r.value);
    for (const r of inputs.pop) {
      const hit = balls.find((b) => b.id === r.id);
      if (!hit) continue;
      if (hit.key !== "") gone.push(hit.key);
      balls = balls.filter((b) => b.id !== r.id);
    }
    if (inputs.clear.some((r) => r.clear)) { balls = []; gone = []; }

    ({ balls, nextId } = reconcile(record, balls, gone, nextId));

    for (const r of inputs.fling) {
      const to = [clamp(r.to[0], 6, 94), clamp(r.to[1], 6, 94)];
      if (r.phase === "cancel" || r.phase === "outside") { aim = null; continue; }
      aim = aim == null ? { a: to, b: to } : { a: aim.a, b: to };
      if (r.phase === "commit") {
        if (balls.length < MAX_BALLS) {
          const vel = [clamp((aim.b[0] - aim.a[0]) * 2.5, -150, 150), clamp((aim.b[1] - aim.a[1]) * 2.5, -150, 150)];
          balls.push({ id: nextId++, key: "", kind: nextKind, pos: [aim.a[0], aim.a[1]], vel, r: 4, pitch: nextPitch, flash: 0, cool: 0 });
        }
        aim = null;
      }
    }
    const kicks = inputs.kick.filter((r) => r.kick).length;
    if (kicks > 0) {
      balls = balls.map((b) => ({ ...b, vel: [b.vel[0] + ((b.id * 37) % 11 - 5) * 12, b.vel[1] - 60 - ((b.id * 23) % 7) * 8] }));
    }

    const pegs = pegsOf(record, state.pegs).map((p) => ({ ...p, flash: Math.max(0, p.flash - dt * 4) }));
    let pushed = 0;
    const sound = (pitch, impact, kind) => {
      hits += 1;
      if (pushed >= MAX_NOTES) return;
      pushed += 1;
      events.note.push({ pitch, level: clamp(impact / 120, 0.15, 1), kind });
    };

    const next = balls.map((b) => {
      let [vx, vy] = [b.vel[0], b.vel[1] + gravity * dt];
      let x = b.pos[0] + vx * dt;
      let y = b.pos[1] + vy * dt;
      let impact = 0;
      // Reflecting the overshoot keeps an elastic shape's height steady.
      if (x < b.r) { x = 2 * b.r - x; impact = Math.max(impact, -vx); vx = -vx * restitution; }
      if (x > 100 - b.r) { x = 2 * (100 - b.r) - x; impact = Math.max(impact, vx); vx = -vx * restitution; }
      if (y < b.r) { y = 2 * b.r - y; impact = Math.max(impact, -vy); vy = -vy * restitution; }
      if (y > 100 - b.r) {
        const over = y - (100 - b.r);
        y = 100 - b.r - over;
        const down = Math.sqrt(Math.max(0, vy * vy - 2 * gravity * over));
        impact = Math.max(impact, down);
        vy = -down * restitution;
      }
      return { ...b, pos: [x, y], vel: [vx, vy], flash: Math.max(0, b.flash - dt * 4), cool: Math.max(0, b.cool - dt), impact };
    });

    for (const b of next) {
      for (const p of pegs) {
        const dx = b.pos[0] - p.x, dy = b.pos[1] - p.y;
        const d = Math.hypot(dx, dy), min = b.r + p.r;
        if (d >= min) continue;
        const nx = d > 0 ? dx / d : 0, ny = d > 0 ? dy / d : -1;
        const along = b.vel[0] * nx + b.vel[1] * ny;
        b.pos = [p.x + nx * min, p.y + ny * min];
        if (along >= 0) continue;
        // A peg gives a little push, so shapes do not settle on top of it.
        const out = Math.max(-along * restitution, 40);
        b.vel = [b.vel[0] + (out - along) * nx, b.vel[1] + (out - along) * ny];
        if (-along > QUIET && b.cool === 0) { sound(p.pitch, -along, b.kind); p.flash = 1; b.flash = 1; b.cool = REST; }
      }
    }
    for (let i = 0; i < next.length; i++) {
      for (let j = i + 1; j < next.length; j++) {
        const a = next[i], c = next[j];
        const dx = c.pos[0] - a.pos[0], dy = c.pos[1] - a.pos[1];
        const d = Math.hypot(dx, dy), min = a.r + c.r;
        if (d >= min || d === 0) continue;
        const nx = dx / d, ny = dy / d, push = (min - d) / 2;
        a.pos = [a.pos[0] - nx * push, a.pos[1] - ny * push];
        c.pos = [c.pos[0] + nx * push, c.pos[1] + ny * push];
        const rel = (c.vel[0] - a.vel[0]) * nx + (c.vel[1] - a.vel[1]) * ny;
        if (rel >= 0) continue;
        const j2 = -(1 + restitution) * rel / 2;
        a.vel = [a.vel[0] - j2 * nx, a.vel[1] - j2 * ny];
        c.vel = [c.vel[0] + j2 * nx, c.vel[1] + j2 * ny];
        if (-rel > QUIET) for (const s of [a, c]) if (s.cool === 0) { sound(s.pitch, -rel, s.kind); s.flash = 1; s.cool = REST; }
      }
    }
    for (const b of next) {
      if (b.impact > QUIET && b.cool === 0) { sound(b.pitch, b.impact, b.kind); b.flash = 1; b.cool = REST; }
    }

    const settled = next.map(({ impact, ...b }) => {
      const s = Math.hypot(b.vel[0], b.vel[1]);
      const k = s > TOP_SPEED ? TOP_SPEED / s : 1;
      return { ...b, pos: [clamp(b.pos[0], b.r, 100 - b.r), clamp(b.pos[1], b.r, 100 - b.r)], vel: [b.vel[0] * k, b.vel[1] * k] };
    });
    return { balls: settled, pegs, gone, aim, nextKind, nextPitch, nextId, hits };
  },
  events: { in: { fling: 64, pop: 16, kick: 16, clear: 16, shape: 16, pitch: 64 }, out: { note: MAX_NOTES } },
});
