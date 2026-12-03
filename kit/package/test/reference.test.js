// A package's generated reference, the part a composer reads to decide what to wire without running code (the
// seams draft's question 7): each port with its seam, note, default or required, and delivery; each frame.
import { test } from "node:test";
import assert from "node:assert/strict";
import { packageReference } from "../index.js";
import { defineDialect, defineUI } from "../../define/index.js";
import { mazeDecl, particlesDecl } from "../../define/fixtures/seams-dialects.js";
import { rack, board, sender } from "../../define/fixtures/families.js";
import { mazeKit, fxKit, tiny } from "../../run/test/helpers.js";

test("a package's reference prints its outputs, inputs and frames", () => {
  const maze = packageReference({ name: "maze", version: "0.2.0", dialect: defineDialect(/** @type {any} */ (mazeDecl())) });
  assert.match(maze, /^# maze 0\.2\.0$/m);
  assert.match(maze, /^## Outputs$/m);
  assert.match(maze, /^- `picked`: `Event<\{ at: point2@cell \}>`: a coin the player picked up during this tick, at its cell; empty most ticks\. Its runtime pushes the records each step\.$/m);
  assert.match(maze, /^- `score`: `f64`: coins picked up so far\.$/m);
  assert.match(maze, /^## Frames$/m);
  assert.match(maze, /^- `cell`: 2 dims, with an extent \("fit" and "stretch" can use it\): grid cells; x right, y down; \(0, 0\) is the center of the top-left cell\.$/m);
  assert.doesNotMatch(maze, /^## Inputs$/m);

  const d = particlesDecl();
  d.ports.in.aim = { seam: "point2@px", required: true, note: "where bursts aim" };
  d.ports.in.burst.delivery = { keepLast: 4 };
  const fx = packageReference({ name: "particles", version: "0.3.0", dialect: defineDialect(/** @type {any} */ (d)) });
  assert.match(fx, /^- `burst`: `Event<\{ at: point2@px \}>`, delivery \{ keepLast: 4 \}, max per step: its runtime's \(not given here\), its record read as `ev` in spawn lambdas: fires every emitter/m);
  assert.match(fx, /^- `radius`: `f64@px`, default 40: how far a burst spreads, in pixels\.$/m);
  assert.match(fx, /^- `aim`: `point2@px`, required: where bursts aim\.$/m);
  assert.match(fx, /^- `px`: 2 dims, with an extent/m);
  assert.match(fx, /the kit's `s`/);
  assert.match(fx, /`vec2@<frame>\/s`/, "the rate is spelled with a placeholder, not a name to copy");
  assert.doesNotMatch(fx, /such as `vec2@px\/s`/);
});

test("a Dialect with no seams says so", () => {
  const d = mazeDecl();
  for (const k of ["ports", "frames"]) delete d[k];
  assert.match(packageReference({ name: "maze", version: "0.1.0", dialect: defineDialect(/** @type {any} */ (d)) }), /No ports or frames: nothing can be wired to this package\./);
});

test("with the runtime, each Event port's line gives its max per step and its delivery, so S116 is no surprise", () => {
  const M = mazeKit({ max: 3 }), F = fxKit({ max: 5, delivery: { keepLast: 2 } });
  const maze = packageReference({ name: "maze", version: "0.2.0", dialect: M.runtime.dialect, runtime: M.runtime });
  assert.match(maze, /^- `picked`: `Event<\{ at: point2@cell \}>`: .*Its runtime pushes at most 3 records per step\.$/m);
  const fx = packageReference({ name: "particles", version: "0.3.0", dialect: F.runtime.dialect, runtime: F.runtime });
  assert.match(fx, /^- `burst`: `Event<\{ at: point2@px \}>`, delivery \{ keepLast: 2 \}, at most 5 records per step, its record read as `ev`/m);
  const bare = packageReference({ name: "particles", version: "0.3.0", dialect: F.runtime.dialect });
  assert.match(bare, /^- `burst`: .*max per step: its runtime's \(not given here\)/m, "without the runtime it says the max is not known here");
});

test("a package's reference prints each family and marks a declared output known when built", () => {
  const r = packageReference({ name: "rack", version: "0.1.0", dialect: rack().dialect });
  assert.match(r, /^- `peak\.<channel>`: `Event<\{ db: f64 \}>`, one per `<channel>` the Program declares: a peak on this channel\. Its runtime pushes the records each step\.$/m);
  assert.match(r, /^- `level\.<channel>`: `f64`, one per `<channel>` the Program declares, default 1: this channel's level\.$/m);
  assert.match(r, /^- `cue\.<channel>`: `Event<\{ gain: f64 = 1 \}>`, one per `<channel>` the Program declares, delivery \{ keepLast: 4 \}/m);
  const s = packageReference({ name: "sender", version: "0.1.0", dialect: sender().dialect });
  assert.match(s, /^- `send\.<instrument>\.<input>`: Event, one per input of a held `<instrument>` Program that this Program names, each with that input's record: what one route sends\./m);
  const b = packageReference({ name: "board", version: "0.1.0", dialect: board().dialect });
  assert.match(b, /^- `names`: `list<str, 3>` \(known when built\): the pedals, as declared\.$/m);
});

/** A kiln controller's package: three views and a Control of each ownership. */
function kiln({ ports = true } = {}) {
  const { grammar } = tiny("kiln", {
    state: { t: "f64" }, inputs: false,
    ports: { out: {}, in: ports ? {
      power: { seam: "Event<{ value: bool }>" }, target: { seam: "Event<{ value: f64 }>" },
      vent: { seam: "Event<{ key: str, value: f64 }>" }, mark: { seam: "Event<{ at: point2@px }>" },
    } : {} },
    frames: ports ? { px: { dims: 2, note: "pixels" }, line: { dims: 1, note: "degrees" } } : {},
  }, { clock: () => ({ demand: true }), init: () => ({ t: 0 }), step: (/** @type {any} */ s) => s, events: ports ? { in: { power: 1, target: 1, vent: 1, mark: 1 } } : {} });
  const local = { kind: "number", min: 0, max: 1, value: 0, to: "param.zoom" };
  const ui = defineUI(grammar, ports ? {
    views: {
      chart: { render: "./chart.js", label: "Curve", frame: "px" },
      log: { panel: "./log.js" },
      gauge: { element: "kiln-gauge", module: "./gauge.js", frame: "line" },
    },
    controls: {
      power: { kind: "toggle", value: false, label: "Power", keys: ["KeyP"] },
      target: { kind: "number", min: 0, max: 1300, value: 20, to: "param.target" },
      vent: { kind: "number", min: 0, max: 1, value: 0, each: () => [{ key: "top" }] },
      mark: { kind: "record" },
      zoom: local,
    },
  } : { views: { log: { panel: "./log.js" } }, controls: { zoom: local } });
  return { name: "kiln", version: "0.1.0", dialect: grammar.dialect, ui };
}

test("a package's reference lists its views by address, with each one's kind and frame", () => {
  const out = packageReference(kiln());
  assert.match(out, /^## Views$/m);
  assert.match(out, /^- `<part>\.view\.chart`: render, labeled "Curve", draws in the frame `px`\.$/m);
  assert.match(out, /^- `<part>\.view\.log`: panel, no frame, so no stack takes it\.$/m);
  assert.match(out, /^- `<part>\.view\.gauge`: custom element, draws in the frame `line` \(not 2-D, so no stack takes it\)\.$/m);
});

test("a package's reference lists its Controls: the part's own, shareable or not, or part-local", () => {
  const out = packageReference(kiln());
  assert.match(out, /^## Controls$/m);
  assert.match(out, /with no wire in the workbench file; `\.hide\(<part>\.in\.<control>\)`/);
  assert.match(out, /^- `power`: toggle, labeled "Power", plays the input `power`, the part's own \(`<part>\.power` on the page\), or shared between parts by a workbench file's wires\. Keys: `KeyP`\.$/m);
  assert.match(out, /^- `target`: number, plays the input `target`, the part's own \(`<part>\.target` on the page\); it writes `param\.target`\.$/m);
  assert.match(out, /^- `vent`: number, keyed \(one instance per key\), plays the input `vent`, the part's own \(`<part>\.vent` on the page\)\.$/m);
  assert.match(out, /^- `mark`: record, plays the input `mark`, the part's own \(`<part>\.mark` on the page\); only the part's view sends it\.$/m);
  assert.match(out, /^- `zoom`: number, part-local: it plays no input, so it takes no wire; it writes `param\.zoom`\.$/m);
});

test("a package's reference says how parts share a Control, only where it has one that can be shared", () => {
  const out = packageReference(kiln());
  assert.match(out, /share one when the workbench file wires `\.wire\(page\.out\.<control>, <part>\.in\.<control>\)`/);
  assert.doesNotMatch(packageReference(kiln({ ports: false })), /share one/);
});

test("a package with views and no ports lists them still, and one with no UI lists neither", () => {
  const bare = packageReference(kiln({ ports: false }));
  assert.match(bare, /No ports or frames: nothing can be wired to this package\./);
  assert.match(bare, /^- `<part>\.view\.log`: panel/m);
  assert.match(bare, /^- `zoom`: number, part-local/m);
  assert.doesNotMatch(bare, /page\.out/);
  const none = packageReference({ ...kiln(), ui: null });
  assert.doesNotMatch(none, /^## (Views|Controls)$/m);
});

test("each 2-D frame says which way it runs on screen, or that nothing fixes it", () => {
  const d = mazeDecl();
  d.frames.loose = { dims: 2, note: "loose units" };
  d.frames.line = { dims: 1, note: "a line", extent: () => ({ min: [0], max: [1] }) };
  const out = packageReference({ name: "maze", version: "0.2.0", dialect: defineDialect(/** @type {any} */ (d)) });
  assert.match(out, /^- `cell`: .*\n {2}- On screen, a view in `cell` has the extent's min at its top left: x grows to the right and y grows downward, so a smaller y is higher\.$/m);
  assert.match(out, /^- `loose`: .*\n {2}- No extent, so the kit fixes no direction on screen for `loose`: only its note can say which way y grows\.$/m);
  assert.match(out, /^- `line`: .*\n(?! {2}-)/m);
});
