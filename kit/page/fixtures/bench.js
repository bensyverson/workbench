// Test fixtures for kit/page. `bench()` is a composed workbench that draws nothing through the kit: a walker (`hero`)
// whose UI declares its own D-pad and fire button (declared Controls, 2026-11-27: the kit has no pad of its own) and a
// jump button is hidden, and a step sequencer (`seq`) whose pattern is a triggers Control and whose tempo is a number
// Control, shown as a layout of generated views. Neither is a founding example: the walker is the smallest part with
// keys, and the sequencer a part that is no game, with Controls and no keys. `frames()` is a host's frame source that
// a test ticks by hand. They live beside test/, not in it, since every file under a test/ folder runs as a test.

import { defineUI, list } from "../../define/index.js";
import { workbench, page, composedOf } from "../../workbench/index.js";
import { tiny } from "../../run/test/helpers.js";

/** The walker's declared Controls: a D-pad on arrows and WASD, a fire button on X and K, and a jump on Z. */
export const WALKER_CONTROLS = Object.freeze({
  pad: { kind: "buttons", buttons: ["up", "down", "left", "right"], keys: { up: ["ArrowUp", "KeyW"], down: ["ArrowDown", "KeyS"], left: ["ArrowLeft", "KeyA"], right: ["ArrowRight", "KeyD"] } },
  fire: { kind: "buttons", buttons: ["held"], keys: { held: ["KeyX", "KeyK"] } },
  jump: { kind: "buttons", buttons: ["held"], keys: { held: ["KeyZ"] } },
});

/** A walker that counts the D-pad's right presses and the fire button's presses, by their $T. */
function walker() {
  return tiny("walk", {
    state: { x: "f64", a: "f64", seen: list("f64", 1000) }, inputs: false,
    ports: { in: { pad: { seam: "Event<{ up: bool, down: bool, left: bool, right: bool }>" }, fire: { seam: "Event<{ held: bool }>" }, jump: { seam: "Event<{ held: bool }>" } } },
  }, {
    clock: () => ({ tick: 1 / 8 }), init: () => ({ x: 0, a: 0, seen: [] }),
    step: (/** @type {any} */ s, /** @type {any} */ c) => {
      let x = s.x, a = s.a;
      const seen = [...s.seen];
      for (const r of c.inputs.pad) { x += r.right ? 1 : 0; seen.push(r.$T); }
      for (const r of c.inputs.fire) a += r.held ? 1 : 0;
      return { x, a, seen };
    },
    events: { in: { pad: 60, fire: 60, jump: 60 } },
  });
}

/** The sequencer's declared Controls: a pattern of sixteen triggers and a tempo, neither keyed. */
export const SEQUENCER_CONTROLS = Object.freeze({
  pattern: { kind: "triggers", count: 16, first: 0 },
  tempo: { kind: "number", min: 40, max: 240, value: 120 },
});

/** A step sequencer: each pattern record sets a step's velocity (a release clears it), the tempo is the last one taken. */
function sequencer() {
  return tiny("seq", {
    state: { steps: list("f64", 16), tempo: "f64", beat: "f64" }, inputs: false,
    ports: { in: { pattern: { seam: "Event<{ index: f64, on: bool, velocity: f64 }>" }, tempo: { seam: "Event<{ value: f64 }>" } } },
  }, {
    clock: () => ({ tick: 1 / 8 }), init: () => ({ steps: new Array(16).fill(0), tempo: 120, beat: 0 }),
    step: (/** @type {any} */ s, /** @type {any} */ c) => {
      const steps = [...s.steps];
      for (const r of c.inputs.pattern) steps[r.index] = r.on ? r.velocity : 0;
      return { steps, tempo: c.inputs.tempo.at(-1)?.value ?? s.tempo, beat: s.beat + 1 };
    },
    events: { in: { pattern: 64, tempo: 4 } },
  });
}

/**
 * The bench: the composed record, its runtimes and the packages that declare its Controls. The page's keys are the
 * walker's (the sequencer's Controls are not keyed), and the composition shows a layout of generated views.
 */
export async function bench() {
  const W = walker(), Q = sequencer();
  const hero = /** @type {any} */ (W.grammar("hero")), seq = /** @type {any} */ (Q.grammar("seq"));
  const walkerUI = { name: "walk", ui: defineUI(W.grammar, { controls: WALKER_CONTROLS }) };
  const seqUI = { name: "seq", ui: defineUI(Q.grammar, { controls: SEQUENCER_CONTROLS }) };
  const packages = [walkerUI, seqUI];
  const runtimes = [W.runtime, Q.runtime];
  const built = workbench("page-bench").part(hero).part(seq)
    .wire(page.out.pad, hero.in.pad).wire(page.out.fire, hero.in.fire).hide(hero.in.jump)
    .wire(page.out.pattern, seq.in.pattern).wire(page.out.tempo, seq.in.tempo)
    .show({ tabs: ["controls", "state"] })
    .build();
  const { composed } = composedOf(built);
  return { composed, runtimes, packages };
}

/** A host's frame source: `requestFrame` keeps each callback, and `tick(ms)` calls the one waiting. */
export function frames() {
  /** @type {Array<(ms: number) => void>} */
  const waiting = [];
  return {
    requestFrame: (/** @type {(ms: number) => void} */ cb) => { waiting.push(cb); return waiting.length; },
    /** @param {number} ms */
    tick(ms) { const cb = waiting.shift(); if (!cb) throw new Error("no frame was asked for"); cb(ms); },
    get waiting() { return waiting.length; },
  };
}
