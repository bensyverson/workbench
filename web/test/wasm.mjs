// The release wasm the boot tests load, and the check that it is the one abi.js describes.
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { VERSION } from "../abi.js";
import { coreImports } from "../compiled.js";

export const wasmPath = fileURLToPath(new URL("../../target/wasm32-unknown-unknown/release/wb_wasm.wasm", import.meta.url));
export const skip = existsSync(wasmPath) ? false : "build the wasm first: cargo build --release --target wasm32-unknown-unknown -p wb-wasm";

const REBUILD = "cargo build --release --target wasm32-unknown-unknown -p wb-wasm";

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
    throw new Error(`the release wasm is stale: rebuild it with ${REBUILD} (it has ${had}; abi.js expects frame version ${expected})`);
  }
}

/**
 * The core over the page's own generic imports for compiled code, counting what it is asked.
 * @param {Uint8Array} bytes
 */
function coreInstance(bytes) {
  const counters = { instantiate: 0, call: 0 };
  /** @type {{ x: any }} */
  const box = { x: null };
  const imports = coreImports(() => box.x);
  const real = imports.env;
  imports.env = {
    instantiate: (...a) => (counters.instantiate++, real.instantiate(...a)),
    call: (...a) => (counters.call++, real.call(...a)),
    release: (...a) => real.release(...a),
  };
  const instance = new WebAssembly.Instance(new WebAssembly.Module(bytes), imports);
  box.x = instance.exports;
  return { instance, counters };
}

/** A fresh instance of the release wasm, as the page makes one: `{ instance, counters }`. */
export async function instantiateCore() {
  return coreInstance(readWasm());
}

/** The release wasm's bytes, after the version check. */
export function readWasm() {
  const bytes = readFileSync(wasmPath);
  checkWasmVersion(bytes, VERSION);
  return bytes;
}
