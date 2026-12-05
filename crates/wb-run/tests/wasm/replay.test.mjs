// The seeded scenario in a wasm build gives the native build's text: every state hash of the run,
// its text hook, and a replay with the same hashes (crates/wb-run/tests/seeded/mod.rs). The native
// test `the_seeded_scenario_gives_its_golden_hashes` pins the golden this reads.
// Build first: cargo build -p wb-run --example wasm_replay --target wasm32-unknown-unknown --profile wasm-dev
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = new URL("../../../../", import.meta.url);
const wasmPath = fileURLToPath(new URL("target/wasm32-unknown-unknown/wasm-dev/examples/wasm_replay.wasm", root));
const goldenPath = fileURLToPath(new URL("crates/wb-run/tests/golden/seeded.txt", root));
const skip = existsSync(wasmPath)
  ? false
  : "build the wasm first: cargo build -p wb-run --example wasm_replay --target wasm32-unknown-unknown --profile wasm-dev";

test("a seeded run and its replay give the native hashes in wasm", { skip }, () => {
  const { exports } = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(wasmPath)), {});
  const n = exports.run();
  const text = new TextDecoder().decode(new Uint8Array(exports.memory.buffer, exports.out_ptr(), n));
  assert.equal(text, readFileSync(goldenPath, "utf8"));
  assert.match(text, /replay: same hashes\n$/);
});
