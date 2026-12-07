// Which V8 wasm tier the timing tools measure in. Shared by interp-speed/time.mjs,
// peg-profile/time-variant.mjs and lir-counts/time-exp.mjs. See README.md, Traps.
//
// By default V8 starts every wasm function in its baseline compiler (Liftoff) and tiers up later, so
// a compiled row moves 15 to 30% (20 samples of PEG: 12.6 to 45.8 ms) while the runner tiers up.
// `--no-liftoff` compiles everything optimized before it first runs: the first call costs about
// 2.5 s, and the samples after it spread a few percent. The steady state is what a pass should be
// sized by, so it is the default; `--liftoff` keeps V8's own tiering.
//
// `v8.setFlagsFromString("--no-liftoff")` after start-up aborts node 26 ("Check failed:
// function_feedback != ..."), so the tool runs itself again under `node --no-liftoff`.

import { spawnSync } from "node:child_process";

const TIERING = "tiering (V8 defaults: Liftoff first)";
const STEADY = "steady (--no-liftoff)";

/**
 * Call first in a tool, before anything compiles wasm. Removes `--liftoff` from `argv` (edited in
 * place). Unless `--liftoff` was given, runs the tool again under `node --no-liftoff` and exits with
 * its status; the tool's own run then returns here with the flag already set.
 * @param {string[]} argv the tool's arguments (`process.argv.slice(2)`)
 * @returns {string} the mode, for the tool's output
 */
export function wasmMode(argv) {
  const i = argv.indexOf("--liftoff");
  if (i >= 0) {
    argv.splice(i, 1);
    return TIERING;
  }
  if (process.execArgv.includes("--liftoff")) return TIERING;
  if (process.execArgv.includes("--no-liftoff")) return STEADY;
  const r = spawnSync(process.execPath, [...process.execArgv, "--no-liftoff", ...process.argv.slice(1)], { stdio: "inherit" });
  process.exit(r.status ?? 1);
}
