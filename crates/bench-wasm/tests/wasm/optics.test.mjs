// The optics port as the core would emit it (tests/golden/optics.json, written by
// `BLESS_GOLDEN=1 cargo test -p bench-wasm --test it optics_module`, which also fails when the file
// is stale): the module validates, has no memory, data or start section, imports only the
// documented names, and exports its entries. A second case shows the constants image is the
// core's to write: with the image at the address the lowering named a string constant reads back,
// without it the module reads zeros.
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";

const path = fileURLToPath(new URL("../golden/optics.json", import.meta.url));
const BUILD = "BLESS_GOLDEN=1 cargo test -p bench-wasm --test it optics_module";
assert.ok(existsSync(path), `${path} is missing: run ${BUILD}`);
const fx = JSON.parse(readFileSync(path, "utf8"));
const fromHex = (h) => Uint8Array.from(h.match(/../g) ?? [], (b) => parseInt(b, 16));

// What a module may import: the core's memory, the run block's address and chunk allocator under
// `env`, and bench-math's functions under `bench_math` (the core exports each as `bench_math_<name>`).
const MATH = ["fmod", "exp", "log", "sin", "cos", "tan", "asin", "acos", "cbrt", "sign", "roundHalfUp", "roundHalfAway", "roundHalfEven", "atan2", "pow", "hypot", "hypot3"];
const ALLOWED = new Set(["env.memory", "env.block", "env.rt_chunk", "env.rt_beat", ...MATH.map((n) => `bench_math.${n}`)]);
// Sections an encoder module may have: types, imports, functions, exports, code.
const SECTIONS = new Set([1, 2, 3, 7, 10]);

function sectionIds(bytes) {
  const ids = [];
  let at = 8;
  while (at < bytes.length) {
    ids.push(bytes[at++]);
    let size = 0, shift = 0, b;
    do { b = bytes[at++]; size |= (b & 0x7f) << shift; shift += 7; } while (b & 0x80);
    at += size;
  }
  return ids;
}

function checkShape(bytes) {
  assert.ok(WebAssembly.validate(bytes), "WebAssembly.validate");
  const mod = new WebAssembly.Module(bytes);
  const imports = WebAssembly.Module.imports(mod).map((i) => `${i.module}.${i.name}`);
  for (const i of imports) assert.ok(ALLOWED.has(i), `an undocumented import ${i}`);
  assert.deepEqual(imports.slice(0, 2), ["env.memory", "env.block"]);
  for (const id of sectionIds(bytes)) assert.ok(SECTIONS.has(id), `section ${id}: a memory, table, global, start, element or data section`);
  return { mod, imports };
}

test("the optics module validates, has only the allowed sections, imports and exports", () => {
  assert.equal(fx.format, 2);
  const bytes = fromHex(fx.module);
  const { mod, imports } = checkShape(bytes);
  assert.deepEqual(imports.slice(2), [...fx.core_imports, "env.rt_beat"], "the imports the lowering listed, in order, then the heartbeat (the module ticks)");
  assert.deepEqual(WebAssembly.Module.exports(mod).map((e) => e.name), fx.entries);
  assert.ok(bytes.length > 1000, "a real module");
});

test("the constants image is written by the core, not the module", () => {
  const c = fx.constants;
  const bytes = fromHex(c.module);
  const { mod } = checkShape(bytes);
  const BLOCK = 16;
  const run = (withImage) => {
    const memory = new WebAssembly.Memory({ initial: 4 });
    const dv = new DataView(memory.buffer);
    dv.setBigUint64(BLOCK, 1000000n, true);
    dv.setBigUint64(BLOCK + 8, 1000000n, true);
    dv.setUint32(BLOCK + 24, 100, true);
    dv.setUint32(BLOCK + 28, 0xffffffff, true);
    const image = fromHex(c.data);
    if (withImage) new Uint8Array(memory.buffer).set(image, fx.data_base);
    const env = {
      memory,
      block: new WebAssembly.Global({ value: "i32", mutable: false }, BLOCK),
      rt_chunk: () => { throw new Error("a constant needs no chunk"); },
      rt_beat: () => {},
    };
    const inst = new WebAssembly.Instance(mod, { env, bench_math: {} });
    const base = 4096, resAt = base + Math.ceil(c.args_size / 16) * 16;
    dv.setUint32(base, 0, true);
    const status = inst.exports[c.entry](base, resAt);
    assert.equal(status, 0);
    const ptr = dv.getUint32(resAt + c.result_at, true);
    const len = dv.getUint32(ptr + 4, true);
    return Buffer.from(memory.buffer, ptr + 12, len).toString("utf8");
  };
  assert.equal(run(true), c.text);
  assert.notEqual(run(false), c.text, "without the image the constant is not there");
});
