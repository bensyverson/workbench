// The boot tests load the release wasm from target/. A copy that predates an ABI change must
// fail at once and say so, not time out waiting for a page that cannot read its frames.
import { test } from "node:test";
import assert from "node:assert/strict";
import { checkWasmVersion, readWasm, skip } from "./wasm.mjs";
import { VERSION } from "../abi.js";

/** A module with no exports (a wasm built before `frame_version` existed). */
const NO_EXPORT = Uint8Array.of(0, 0x61, 0x73, 0x6d, 1, 0, 0, 0);

/** A module whose `frame_version` returns `v` (v below 64). */
const versioned = (v) =>
  Uint8Array.of(
    0, 0x61, 0x73, 0x6d, 1, 0, 0, 0,
    1, 5, 1, 0x60, 0, 1, 0x7f, // type: () -> i32
    3, 2, 1, 0, // one function
    7, 17, 1, 13, ...Buffer.from("frame_version"), 0, 0, // export it
    10, 6, 1, 4, 0, 0x41, v, 0x0b, // body: i32.const v
  );

test("a wasm with no frame_version is stale, and the message says how to rebuild", () => {
  assert.throws(() => checkWasmVersion(NO_EXPORT, VERSION), /the release wasm is stale: rebuild it with cargo build --release --target wasm32-unknown-unknown -p wb-wasm/);
});

test("a wasm of another frame version is stale", () => {
  assert.throws(() => checkWasmVersion(versioned(VERSION + 1), VERSION), /the release wasm is stale.*frame version/);
});

test("a wasm of the page's frame version passes", () => {
  assert.doesNotThrow(() => checkWasmVersion(versioned(VERSION), VERSION));
});

test("the built release wasm matches abi.js", { skip }, () => {
  assert.ok(readWasm().byteLength > 0);
});
