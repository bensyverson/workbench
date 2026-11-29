// Test fixtures for kit/page. `bench()` is a composed workbench that draws nothing through the kit: a walker (`hero`)
// whose UI declares its own D-pad and fire button (declared Controls, 2026-11-27: the kit has no pad of its own) and a
// jump button no wire takes, and a step sequencer (`seq`) whose pattern is a triggers Control and whose tempo is a number
// Control, shown as a layout of generated views. Neither is a founding example: the walker is the smallest part with
// keys, and the sequencer a part that is no game, with Controls and no keys. `drawnBench()` is the older composition,
// whose shown part (`scr`, kit/draw's screen fixture) layers the maze's picture under a HUD, with the maze package
// loaded by kit/package and a PNG header for its sheet; it serves the tests of the older picture path and goes with it.
// Both share a fake Canvas 2D context that records every call. They live beside test/, not in it, since every file
// under a test/ folder runs as a test.

import { defineRuntime, defineUI, list, KIT_VERSION } from "../../define/index.js";
import { compose, page, tabs } from "../../compose/index.js";
import { loadPackage, hashText } from "../../package/index.js";
import { pngHeader } from "../../package/fixtures/png.js";
import { drawnMaze, screen, GRID } from "../../draw/fixtures/draw-dialects.js";
import { tiny, mazeStep } from "../../run/test/helpers.js";

const right = "(pl, pad) => { pl.dx = 1; }";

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
 * walker's (the sequencer's Controls are not keyed), and the composition shows a layout of generated views, so the
 * page has no canvas stage to miss.
 */
export async function bench() {
  const W = walker(), Q = sequencer();
  const hero = /** @type {any} */ (W.grammar("hero")), seq = /** @type {any} */ (Q.grammar("seq"));
  const walkerUI = { name: "walk", ui: defineUI(W.grammar, { controls: WALKER_CONTROLS }) };
  const seqUI = { name: "seq", ui: defineUI(Q.grammar, { controls: SEQUENCER_CONTROLS }) };
  const packages = [walkerUI, seqUI];
  const runtimes = [W.runtime, Q.runtime];
  const composed = compose("page-bench").part(hero).part(seq)
    .wire(page.out.pad, hero.in.pad).wire(page.out.fire, hero.in.fire)
    .wire(page.out.pattern, seq.in.pattern).wire(page.out.tempo, seq.in.tempo)
    .show(tabs("controls", "state"))
    .build({ runtimes, packages });
  return { composed, runtimes, packages };
}

/**
 * The older bench, for the picture path: the composed record, its runtimes and the loaded maze package. `profile` builds it for a renderer
 * profile; `maze` changes the maze's declaration (its sheet has a file unless the change removes it).
 * @param {{ profile?: string, maze?: (d: any) => void, png?: Uint8Array, still?: boolean, layered?: boolean }} [o]  `still`: the player stands still, so the coin is never picked;
 *   `layered`: the screen does not take the maze's picture, and the page shows a layer of the screen under the maze
 */
export async function drawnBench(o = {}) {
  const mg = drawnMaze((d) => { d.images.sheet.file = "art/sheet.png"; o.maze?.(d); });
  const sg = screen();
  const W = walker();
  const coinsOf = (/** @type {string[]} */ grid) => grid.flatMap((row, y) => [...row].flatMap((ch, x) => (ch === "c" ? [{ x, y }] : [])));
  const runtimes = [
    defineRuntime(mg, {
      clock: () => ({ tick: 1 / 8 }),
      init: (/** @type {any} */ r) => ({ t: 0, score: 0, player: { x: 1, y: 1 }, home: [1, 1], grid: r.grid, coins: coinsOf(r.grid) }),
      step: (/** @type {any} */ s, /** @type {any} */ ctx) => { const n = mazeStep(s, ctx); return { ...n, coins: coinsOf(n.grid) }; },
      events: { out: { picked: 8 } },
    }),
    defineRuntime(sg, { clock: () => ({ tick: 1 / 8 }), init: () => ({ t: 0 }), step: (/** @type {any} */ s, /** @type {any} */ ctx) => ({ t: s.t + ctx.dt }) }),
    W.runtime,
  ];
  const level = /** @type {any} */ (mg("level")).grid(GRID).control(o.still ? "(pl, pad) => { pl.dx = 0; }" : right);
  const scr = /** @type {any} */ (sg("scr")).size({ width: 40, height: 32 });
  const hero = /** @type {any} */ (W.grammar("hero"));
  const c = compose("page-bench").part(level).part(scr).part(hero)
    .frame(level.frame.cell, scr.frame.px, { scale: 8, offset: 4 })
    .wire(level.out.score, scr.in.score)
    .wire(page.out.pad, hero.in.pad).wire(page.out.fire, hero.in.fire);
  if (o.layered) c.show(scr.out.view, level.out.view); else c.wire(level.out.view, scr.in.board).show(scr);
  const walkerUI = { name: "walk", ui: defineUI(W.grammar, { controls: WALKER_CONTROLS }) };
  const composed = c.build({ runtimes, packages: [walkerUI], ...(o.profile ? { profile: o.profile } : {}) });
  return { composed, runtimes, packages: [await mazePackage(mg, o.png ?? pngHeader(16, 8)), walkerUI] };
}

/** The maze as a loaded package holding its sheet's bytes. @param {any} grammar @param {Uint8Array} png */
async function mazePackage(grammar, png) {
  const src = { "maze.dialect.js": `import { defineDialect } from "kit/define";\n`, "maze.grammar.js": `import { defineGrammar } from "kit/define";\nimport "./maze.dialect.js";\n` };
  const all = { ...src, "art/sheet.png": png };
  /** @type {Record<string, string>} */
  const hashes = {};
  for (const [p, t] of Object.entries(all)) hashes[p] = await hashText(t);
  const manifest = { name: "maze", version: "0.1.0", kit: KIT_VERSION, entry: { dialect: "maze.dialect.js", grammar: "maze.grammar.js" }, files: hashes };
  const loaded = await loadPackage({ ...all, "wb-package.json": JSON.stringify(manifest) }, { kitVersion: KIT_VERSION, importModule: async (p) => (p === "maze.dialect.js" ? { d: grammar.dialect } : { g: grammar }) });
  if (loaded.diagnostics.length) throw new Error(loaded.diagnostics.map((d) => d.message).join("\n"));
  return loaded;
}

/** A Canvas 2D context that records each call as [name, ...args] and each property it is given as ["=name", value]. */
export function fakeContext() {
  /** @type {unknown[][]} */
  const calls = [];
  const target = { calls, canvas: { width: 40, height: 32 } };
  const ctx = new Proxy(target, {
    get(t, k) {
      if (k in t) return /** @type {any} */ (t)[k];
      if (typeof k !== "string") return undefined;
      return (/** @type {unknown[]} */ ...args) => { calls.push([k, ...args]); return k === "measureText" ? { width: 8 } : undefined; };
    },
    set(_, k, v) { calls.push([`=${String(k)}`, v]); return true; },
  });
  return /** @type {any} */ (ctx);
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
