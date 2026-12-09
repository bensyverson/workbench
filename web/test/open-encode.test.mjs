// The page's encoder of the `load_texts` buffer writes the bytes the core's `wb_abi::Open` pins (crates/wb-abi/tests/it/open.rs).
import { test } from "node:test";
import assert from "node:assert/strict";
import { encodeOpen } from "../abi.js";

const hex = (b) => Array.from(b, (x) => x.toString(16).padStart(2, "0")).join("");

test("encodeOpen writes the layout the core reads", () => {
  const bytes = encodeOpen({
    program: { name: "a", text: "b" },
    packages: [{ label: "l", files: [{ path: "p", bytes: Uint8Array.of(9) }] }],
    book: [{ path: "q", bytes: Uint8Array.of(8) }],
  });
  assert.equal(hex(bytes), "01" + "01000000" + "61" + "01000000" + "62" + "01000000" + "01000000" + "6c" + "01000000" + "01000000" + "70" + "01000000" + "09" + "01000000" + "01000000" + "71" + "01000000" + "08");
});

test("an open with no Program and no package is one flag and two zero counts", () => {
  assert.equal(hex(encodeOpen({})), "00" + "00000000" + "00000000");
});
