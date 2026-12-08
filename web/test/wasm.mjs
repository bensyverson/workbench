// The wasm the page's tests load (the `wasm-dev` build of wb-wasm, which the pre-commit hook keeps
// fresh), and the checks that it is current and the one abi.js describes. A missing or stale wasm
// fails the suites with the build command; nothing skips.
import { readFileSync, statSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { VERSION } from "../abi.js";
import { coreImports } from "../compiled.js";
import { newestSource, root } from "../../crates/bench-wasm-check/tests/harness.mjs";

export const wasmPath = fileURLToPath(new URL("../../target/wasm32-unknown-unknown/wasm-dev/wb_wasm.wasm", import.meta.url));
export const BUILD = "cargo build -p wb-wasm --target wasm32-unknown-unknown --profile wasm-dev && touch target/wasm32-unknown-unknown/wasm-dev/wb_wasm.wasm";
const REBUILD = BUILD;

/**
 * Throws, naming the build command, unless the wasm exists and is no older than the Rust sources
 * it builds from.
 * @param {string} file
 * @param {number} newest the newest source's mtime in ms
 */
export function assertBuilt(file, newest) {
  let built;
  try { built = statSync(file).mtimeMs; } catch { throw new Error(`${file} is missing: run ${BUILD}`); }
  if (built < newest) throw new Error(`${file} is older than the Rust sources: run ${BUILD}`);
}

/**
 * Throws unless the module's `frame_version` is `expected`: a wasm that predates an ABI change
 * would otherwise hang a boot test until it times out with a message about something else.
 * @param {Uint8Array} bytes
 * @param {number} expected
 */
export function checkWasmVersion(bytes, expected) {
  const x = coreInstance(bytes).instance.exports;
  const had = typeof x.frame_version === "function" ? `frame version ${x.frame_version()}` : "no frame version";
  if (had !== `frame version ${expected}`) {
    throw new Error(`the wasm is stale: rebuild it with ${REBUILD} (it has ${had}; abi.js expects frame version ${expected})`);
  }
}

/**
 * The core over the page's own generic imports for compiled code, counting what it is asked.
 * @param {Uint8Array} bytes
 */
function coreInstance(bytes) {
  const counters = { instantiate: 0, call: 0, beat: 0 };
  /** @type {{ x: any }} */
  const box = { x: null };
  const imports = coreImports(() => box.x);
  const real = imports.env;
  imports.env = {
    instantiate: (...a) => (counters.instantiate++, real.instantiate(...a)),
    call: (...a) => (counters.call++, real.call(...a)),
    release: (...a) => real.release(...a),
    beat: () => (counters.beat++, real.beat()),
  };
  const instance = new WebAssembly.Instance(new WebAssembly.Module(bytes), imports);
  box.x = instance.exports;
  return { instance, counters };
}

/** A fresh instance of the wasm, as the page makes one: `{ instance, counters }`. */
export async function instantiateCore() {
  return coreInstance(readWasm());
}

/** The wasm's bytes, after the version check. */
export function readWasm() {
  assertBuilt(wasmPath, newestSource(root, "wb-wasm"));
  const bytes = readFileSync(wasmPath);
  checkWasmVersion(bytes, VERSION);
  return bytes;
}
