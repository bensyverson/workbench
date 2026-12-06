// The seeded scenarios in a wasm build give the native build's text: every state hash of the run,
// its text hook, and a replay with the same hashes. One Program's (crates/wb-run/tests/seeded/mod.rs,
// pinned by `the_seeded_scenario_gives_its_golden_hashes`) and two workbenches' composed runs
// (crates/wb-run/tests/composed/mod.rs, pinned by `a_seeded_camera_run_replays_with_its_golden_hashes`
// and `a_seeded_survey_run_replays_with_its_golden_hashes`).
// Build first: cargo build -p wb-run --example wasm_replay --target wasm32-unknown-unknown --profile wasm-dev
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = new URL("../../../../", import.meta.url);
const wasmPath = fileURLToPath(new URL("target/wasm32-unknown-unknown/wasm-dev/examples/wasm_replay.wasm", root));
const golden = (name) => readFileSync(fileURLToPath(new URL(`crates/wb-run/tests/golden/${name}.txt`, root)), "utf8");
const skip = existsSync(wasmPath)
  ? false
  : "build the wasm first: cargo build -p wb-run --example wasm_replay --target wasm32-unknown-unknown --profile wasm-dev";

/** Runs the export `name` in a fresh instance and reads the text it answers. */
function text(name) {
  const { exports } = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(wasmPath)), {});
  const n = exports[name]();
  return new TextDecoder().decode(new Uint8Array(exports.memory.buffer, exports.out_ptr(), n));
}

test("a seeded run and its replay give the native hashes in wasm", { skip }, () => {
  const out = text("run");
  assert.equal(out, golden("seeded"));
  assert.match(out, /replay: same hashes\n$/);
});

test("a seeded run of the designed camera workbench replays with the native hashes in wasm", { skip }, () => {
  const out = text("run_camera");
  assert.equal(out, golden("workbench-camera"));
  assert.match(out, /replay: same hashes\n$/);
});

test("a seeded run of the survey workbench replays with the native hashes in wasm", { skip }, () => {
  const out = text("run_survey");
  assert.equal(out, golden("workbench-survey"));
  assert.match(out, /replay: same hashes\n$/);
});
