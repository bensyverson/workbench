// The `memory` trap on the compiled engine under V8 (leaf ZWGj0K): the check cdylib runs a Program under a memory limit
// compiled and on the LIR interpreter, at one byte under its need, at its need and at a small limit, and compares how
// each run ended (the trap's kind and site, or the value) and its counts. C and wasmi are held to the same interpreter
// natively (crates/bench-c/tests/it/memory.rs and memory_wasm.rs, whose two Programs and limit these are).
import assert from "node:assert/strict";
import test from "node:test";
import { load } from "./harness.mjs";

const LIMIT = 48 << 10;
const LIST = "bench 1\nfn main() -> int {\n  var xs: [int] = []\n  for i in 0 ..< 100000 {\n    xs.push(i)\n  }\n  return xs.count\n}\n";
const STRING = 'bench 1\nfn main() -> int {\n  var s = ""\n  for i in 0 ..< 10000 {\n    s = s + "abcdefgh"\n  }\n  return s.chars.count\n}\n';

/** @param {any} core @param {string} src */
function askMemory(core, src) {
  const x = core.x;
  const bytes = new TextEncoder().encode(JSON.stringify({ src, limit: LIMIT }));
  const p = x.check_alloc(bytes.length);
  new Uint8Array(x.memory.buffer, p, bytes.length).set(bytes);
  const n = x.check_memory(p, bytes.length);
  return new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.check_out(), n).slice());
}

for (const [name, src] of /** @type {const} */ ([["a list", LIST], ["a string", STRING]])) {
  test(`${name} that outgrows a memory limit traps memory compiled where the LIR interpreter does`, () => {
    const got = askMemory(load(), src);
    assert.match(got, /^ok need=\d+ traps=2$/, got);
  });
}
