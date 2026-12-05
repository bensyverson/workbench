// The release wasm the boot tests load, and the check that it is the one abi.js describes.
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { VERSION } from "../abi.js";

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
  const x = new WebAssembly.Instance(new WebAssembly.Module(bytes), {}).exports;
  const had = typeof x.frame_version === "function" ? `frame version ${x.frame_version()}` : "no frame version";
  if (had !== `frame version ${expected}`) {
    throw new Error(`the release wasm is stale: rebuild it with ${REBUILD} (it has ${had}; abi.js expects frame version ${expected})`);
  }
}

/** The release wasm's bytes, after the version check. */
export function readWasm() {
  const bytes = readFileSync(wasmPath);
  checkWasmVersion(bytes, VERSION);
  return bytes;
}
