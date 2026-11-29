// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// Between two cuts of the view-is-the-web deletion (leaf 62chBm done, kit/define's and kit/draw's cut to come): a
// Dialect may still declare a Draw port, and nothing builds or shows it. kit/compose refuses a wire of one (S102: what
// crosses a seam between packages is data, never a picture), and kit/run steps a part that declares one as any other,
// with no list beside its state. It lives here, with the fixtures that declare Draw ports, and goes with this folder.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineRuntime } from "../../define/index.js";
import { compose } from "../../compose/index.js";
import { createRun, replay } from "../../run/index.js";
import { mazeStep } from "../../run/test/helpers.js";
import { drawnMaze, screen, GRID } from "../fixtures/draw-dialects.js";

const coinsOf = (grid) => grid.flatMap((row, y) => [...row].flatMap((ch, x) => (ch === "c" ? [{ x, y }] : [])));

function bench() {
  const mg = drawnMaze(), sg = screen((d) => { d.state.seen = "f64"; d.state.score = "f64"; });
  const runtimes = [
    defineRuntime(mg, {
      clock: () => ({ tick: 1 / 8 }),
      init: (r) => ({ t: 0, score: 0, player: { x: 1, y: 1 }, home: [1, 1], grid: r.grid, coins: coinsOf(r.grid) }),
      step: (s, ctx) => { const n = mazeStep(s, ctx); return { ...n, coins: coinsOf(n.grid) }; },
      events: { out: { picked: 8 } },
    }),
    defineRuntime(sg, { clock: () => ({ tick: 1 / 8 }), init: () => ({ t: 0, seen: 0, score: 0 }), step: (s, ctx) => ({ t: s.t + ctx.dt, seen: s.seen + ctx.inputs.board.length, score: ctx.inputs.score }) }),
  ];
  const level = mg("level").grid(GRID).control("(pl, pad) => { pl.dx = 1; }");
  const scr = sg("scr").size({ width: 40, height: 32 });
  const glue = () => compose("no-wire").part(level).part(scr).frame(level.frame.cell, scr.frame.px, { scale: 8, offset: 4 });
  return { level, scr, glue, runtimes };
}

test("a wire of a Draw output into a Draw input is S102, with a fix that says to stack views; a value wire between the same parts builds", () => {
  const { level, scr, glue, runtimes } = bench();
  const ds = glue().wire(level.out.view, scr.in.board).wire(level.out.score, scr.in.score).show(scr).check({ runtimes }).filter((d) => d.severity === "error");
  assert.deepEqual(ds.map((d) => d.code), ["S102"]);
  assert.match(ds[0].message, /level\.out\.view cannot feed scr\.in\.board: Draw<\d+>@cell is a picture, and a wire carries values and Events/);
  assert.match(ds[0].fix, /\.show\(stack\(<part>\.view\.<view>, <part>\.view\.<view>\)\)/);
  assert.equal(ds[0].from.port, "out.view");
  const built = glue().wire(level.out.score, scr.in.score).show(scr).build({ runtimes });
  assert.deepEqual(built.wires.map((w) => `${w.from} → ${w.to}`), ["level.out.score → scr.in.score"]);
  assert.deepEqual(Object.keys(built), ["name", "clock", "viewControls", "parts", "wires", "frames", "show"]);
});

test("a part whose Dialect declares Draw ports steps, rewinds and replays as any other: a snapshot is its state, and its Draw input reads its default", () => {
  const { level, scr, glue, runtimes } = bench();
  const composed = glue().wire(level.out.score, scr.in.score).show(scr).build({ runtimes });
  const run = createRun(composed, { runtimes, checkpointEvery: 0.125 }).runUntil(1);
  assert.deepEqual(run.diagnostics.filter((d) => d.severity === "error"), []);
  assert.deepEqual(Object.keys(run.snapshot("level")), ["state", "revision", "T"]);
  assert.ok(run.state("level").score > 0, "the maze picked a coin");
  assert.equal(run.state("scr").score, run.state("level").score, "the value wire carried the score");
  assert.equal(run.state("scr").seen, 0, "no list reached the Draw input: it read its default, []");
  assert.equal(run.output("level", "view"), null, "no reader is compiled for a Draw output");
  const want = run.hashes.map((h) => `${h.T} ${h.hash}`);
  run.rewind(0.375);
  run.runUntil(1);
  assert.deepEqual(run.hashes.map((h) => `${h.T} ${h.hash}`), want);
  assert.equal(replay(composed, { runtimes }, JSON.parse(JSON.stringify(run.record()))).ok, true);
});
