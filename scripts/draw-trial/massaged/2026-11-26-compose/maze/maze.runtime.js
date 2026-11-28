import { defineRuntime } from "kit/define";
import { maze } from "./maze.grammar.js";

// One step: the Program's control lambda sets the player's intent from the D-pad, then the player walks that many
// cells (at most MAX_STEPS), stopping at a wall, and picks up each coin it enters, pushing one coin record each.

const MAX_STEPS = 4; // the dash param's max: a step walks at most this many cells, so picks at most this many coins
const RELEASED = { up: false, down: false, left: false, right: false, a: false, b: false };
const NO_PAD = { up: false, down: false, left: false, right: false };
const countCoins = (grid) => grid.reduce((n, row) => n + [...row].filter((c) => c === "c").length, 0);
// The walls and coins of the grid, row by row, then the player, so the player is drawn on top.
const thingsOf = (grid, player) => [
  ...grid.flatMap((row, y) => [...row].flatMap((c, x) => (c === "#" ? [{ kind: "wall", x, y }] : c === "c" ? [{ kind: "coin", x, y }] : []))),
  { kind: "player", x: player.x, y: player.y },
];

export const mazeRuntime = defineRuntime(maze, {
  clock: (record) => ({ tick: record.tick ?? 1 / 8 }),
  init: (record) => {
    const player = { x: record.start.x, y: record.start.y };
    return { t: 0, pad: NO_PAD, score: 0, coinsLeft: countCoins(record.grid), player, grid: [...record.grid], size: { cols: record.grid[0].length, rows: record.grid.length }, things: thingsOf(record.grid, player) };
  },
  step(state, { dt, kernels, inputs, events }) {
    const pl = { x: state.player.x, y: state.player.y, dx: 0, dy: 0, steps: 0 };
    // the pad is held from the last record taken until the next one; a direction true in any record of this instant
    // counts for this step, so a tap shorter than the tick moves once instead of being cancelled by its own release
    const last = inputs.pad.length ? inputs.pad.at(-1) : state.pad;
    const touched = inputs.pad.some((r) => r.up || r.down || r.left || r.right);
    const pad = touched ? {
      ...last,
      up: last.up || inputs.pad.some((r) => r.up),
      down: last.down || inputs.pad.some((r) => r.down),
      left: last.left || inputs.pad.some((r) => r.left),
      right: last.right || inputs.pad.some((r) => r.right),
    } : last;
    kernels.control(pl, { ...RELEASED, ...pad });
    const dx = Math.sign(pl.dx), dy = Math.sign(pl.dy);
    let { x, y } = state.player;
    let grid = state.grid, score = state.score, coinsLeft = state.coinsLeft;
    for (let i = 0; i < Math.min(MAX_STEPS, Math.max(0, Math.floor(pl.steps))); i++) {
      const row = grid[y + dy];
      if (row === undefined || row[x + dx] === undefined || row[x + dx] === "#") break;
      x += dx;
      y += dy;
      if (grid[y][x] === "c") {
        grid = grid.map((r, j) => (j === y ? r.slice(0, x) + "." + r.slice(x + 1) : r));
        score += 1;
        coinsLeft -= 1;
        events.coin.push({ cell: [x, y] });
      }
    }
    return { ...state, pad: { up: last.up, down: last.down, left: last.left, right: last.right }, t: state.t + dt, score, coinsLeft, player: { x, y }, grid, things: thingsOf(grid, { x, y }) };
  },
  events: { in: { pad: 128 }, out: { coin: MAX_STEPS } },
});
