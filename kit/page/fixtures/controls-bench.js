// Fixtures for declared Controls on the page (project/2026-11-27-controls-draft.md): `synthPage`, a synth whose UI
// declares one Control of each keyed kind, all wired but `spare`, which is hidden; and `lensPage`, a lens bench whose UI declares one
// framed view (the frame its Grips are given in, no stage) and whose surfaces are Grips, with an optional keyed zoom
// Control. Neither is a founding example. They live beside test/, since every file under a test/ folder runs as a test.

import { workbench, page, composedOf } from "../../workbench/index.js";
import { defineUI, list, struct, data, run } from "../../define/index.js";
import { tiny } from "../../run/test/helpers.js";
import { createPage } from "../index.js";
import { frames } from "./bench.js";

const NOTES = "Event<{ index: f64, on: bool, velocity: f64 }>";

/** The synth's declared Controls; `spare`'s input is hidden, so it is not on the page. */
export const SYNTH_CONTROLS = Object.freeze({
  pads: { kind: "buttons", buttons: ["hold", "latch"], keys: { hold: ["KeyH", "Space"], latch: ["KeyL"] } },
  notes: { kind: "triggers", count: 4, first: 60, keys: ["KeyA", "KeyS", "KeyD", "KeyF"] },
  tempo: { kind: "number", min: 40, max: 240, value: 120, step: 50, keys: { down: ["Minus"], up: ["Equal"] } },
  wave: { kind: "choice", options: ["sine", "saw", "square"], value: "sine", keys: { prev: ["BracketLeft"], next: ["BracketRight"] } },
  mute: { kind: "toggle", value: false, keys: ["KeyM"] },
  word: { kind: "text", value: "" },
  spare: { kind: "number", min: 0, max: 1, value: 0, keys: { up: ["KeyU"], down: ["KeyJ"] } },
});

/** The synth part, its UI and a composition wiring every Control but `spare`. @param {Record<string, any>} [controls] */
export function synthKit(controls = SYNTH_CONTROLS) {
  const t = tiny("synth", {
    state: { n: "f64" }, inputs: false,
    ports: { in: {
      pads: { seam: "Event<{ hold: bool, latch: bool }>" }, notes: { seam: NOTES }, tempo: { seam: "Event<{ value: f64 }>" },
      wave: { seam: "Event<{ value: 'sine' | 'saw' | 'square' }>" }, mute: { seam: "Event<{ value: bool }>" }, word: { seam: "Event<{ value: str }>" }, spare: { seam: "Event<{ value: f64 }>" },
    } },
  }, { clock: () => ({ frame: true }), init: () => ({ n: 0 }), step: (/** @type {any} */ s) => s, events: { in: { pads: 4, notes: 64, tempo: 4, wave: 4, mute: 4, word: 4, spare: 4 } } });
  const ui = defineUI(t.grammar, { controls });
  const p = /** @type {any} */ (t.grammar("fm"));
  let c = workbench("play").part(p);
  for (const n of Object.keys(controls)) c = n === "spare" ? c.hide(p.in[n]) : c.wire(/** @type {any} */ (page.out)[n], p.in[n]);
  const packages = [{ name: "synth", ui }];
  const { composed } = composedOf(c.show("controls").build());
  return { ...t, ui, packages, composed, runtimes: [t.runtime] };
}

/** A page on the synth. @param {Record<string, any>} [o]  more createPage options */
export function synthPage(o = {}) {
  const k = synthKit(o.controls);
  const f = frames();
  const pg = createPage({ composed: k.composed, runtimes: k.runtimes, packages: k.packages, requestFrame: f.requestFrame, ...(o.keys ? { keys: o.keys } : {}) });
  return { page: pg, f, kit: k };
}

/** The control inputs a page logged, as [name, value]. @param {any} pg */
export const logged = (pg, kind = "control") => pg.run.log.inputs.filter((/** @type {any} */ e) => e.kind === kind).map((/** @type {any} */ e) => (kind === "control" ? [e.name, e.value] : e));

/** The lens board's one view: its pixel frame, which is the frame its Grips are given in. */
const BOARD_VIEW_DECL = Object.freeze({ element: "lens-bench", module: "./lens-bench.js", frame: "px" });

/**
 * The lens bench: `board`, a part with a pixel frame (100 by 100) and a view of it, whose surfaces are Grips; the part
 * declares a view and nothing else to show, so a Grip is dragged by the point of the view's own frame, as a view sends
 * it. `keyed` gives the board a key-mapped zoom Control, wired, so the page starts locked.
 * @param {{ keyed?: boolean, grips?: Record<string, any> }} [o]
 */
export function lensKit(o = {}) {
  const board = tiny("lens", {
    state: { t: "f64", grips: list(struct({ x: "f64", y: "f64", dx: "f64", dy: "f64", target: "str" }), 4) }, inputs: false,
    frames: { px: { dims: 2, note: "pixels", extent: () => ({ min: [0, 0], max: [100, 100] }) } },
    ports: { in: { zoom: { seam: "Event<{ value: f64 }>" } }, out: {} },
    slots: { surface: { kind: "decl", args: [data({ radius: data("number", { min: 0, max: 40 }) })] } },
  }, {
    clock: () => ({ tick: 1 / 60 }), events: { in: { zoom: 4 } },
    init: () => ({ t: 0, grips: [{ x: 50, y: 50, dx: 1, dy: 0, target: "arg.b.surface#0:0.radius" }, { x: 20, y: 20, dx: 0, dy: 1, target: "arg.b.surface#9:0.radius" }] }),
    step: (/** @type {any} */ s) => s,
  });
  const boardUI = defineUI(board.grammar, {
    views: { bench: BOARD_VIEW_DECL },
    ...(o.keyed ? { controls: { zoom: { kind: "number", min: 1, max: 4, value: 1, keys: { up: ["Equal"], down: ["Minus"] } } } } : {}),
    grips: o.grips ?? {
      radius: { each: "grips", kind: "length", at: (/** @type {any} */ g) => [g.x, g.y], axis: (/** @type {any} */ g) => [g.dx, g.dy], to: (/** @type {any} */ g) => g.target, label: "radius" },
    },
  });
  // the board's calls are numbered across its slots in declaration order (kit/define's Ref ids): param, then surface
  const program = () => /** @type {any} */ (board.grammar("b")).param("focus", { value: 5 }).surface({ radius: 10 });
  const b = program();
  let c = workbench("bench").part(b).show(b);
  if (o.keyed) c = c.wire(/** @type {any} */ (page.out).zoom, b.in.zoom);
  const packages = [{ name: "lens", ui: boardUI }];
  const runtimes = [board.runtime];
  const { composed } = composedOf(c.build());
  // the board's record is run's, so a rebuild with an argument's override builds the same Program
  const built = run(program).record;
  composed.parts = composed.parts.map((/** @type {any} */ p) => (p.name === "b" ? { ...p, record: built } : p));
  /** @param {string} _part @param {Record<string, unknown>} values @param {{ args?: Record<string, unknown> }} [more] */
  const build = (_part, values, more = {}) => /** @type {any} */ (run(program, { values, ...(more.args ? { args: more.args } : {}) })).record;
  return { board, packages, runtimes, composed, build, program };
}

/** A page on the lens bench. @param {Record<string, any>} [o] */
export function lensPage(o = {}) {
  const k = lensKit(o);
  const f = frames();
  const pg = createPage({ composed: k.composed, runtimes: k.runtimes, packages: k.packages, requestFrame: f.requestFrame, run: { build: k.build } });
  return { page: pg, f, kit: k };
}
