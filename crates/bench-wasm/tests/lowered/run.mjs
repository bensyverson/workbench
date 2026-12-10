// Runs the modules `LOWERED_OUT=<path> cargo test -p bench-wasm --test it lowered_corpus` wrote
// (every corpus program the lowering compiles) in node and compares each call with what the LIR
// interpreter gave: status, trap kind and site, steps, cells, peak depth and the result area's
// bytes. A program with heap values runs on a memory laid out as the interpreter's is (the run
// block, the constants image, then chunks handed out in order, so every pointer in the result
// is the same address); one that imports the core's blob functions or a math function is validated only. Usage: node crates/bench-wasm/tests/lowered/run.mjs <path>. Exits 1 on any difference.
import { readFileSync } from "node:fs";

const cases = JSON.parse(readFileSync(process.argv[2], "utf8"));
const fromHex = (h) => Uint8Array.from(h.match(/../g) ?? [], (b) => parseInt(b, 16));
const BLOCK = 16, MIN_CHUNK = 64 << 10, STEPS = 0, CELLS = 8, PEAK = 20, DEPTH_LIMIT = 24, HELD = 28, TRAP_KIND = 32, TRAP_SITE = 36;
let ok = 0, bad = 0, validated = 0;
for (const c of cases) {
  const bytes = fromHex(c.hex);
  if (!WebAssembly.validate(bytes)) { console.log("INVALID", c.name); bad++; continue; }
  validated++;
  const mod = new WebAssembly.Module(bytes);
  for (const call of c.calls) {
    const memory = new WebAssembly.Memory({ initial: 4 });
    const grow = (end) => { const need = Math.ceil(end / 65536) - memory.buffer.byteLength / 65536; if (need > 0) memory.grow(need); };
    const up16 = (n) => (n + 15) & ~15;
    // The interpreter's region: a guard and the run block, the constants image, then chunks.
    let top = c.data_base;
    const image = fromHex(c.data);
    if (image.length) {
      grow(top + image.length);
      new Uint8Array(memory.buffer).set(image, top);
      top = up16(top + image.length);
    }
    const chunk = (min) => { const at = top; top = at + up16(Math.max(min, MIN_CHUNK)); grow(top); return at; };
    if (chunk(call.area) !== call.base) { bad++; console.log("DIFF", c.name, "the entry area is not where the interpreter put it"); continue; }
    const dv = new DataView(memory.buffer);
    const [steps, depth, cells] = call.budget;
    dv.setBigUint64(BLOCK + STEPS, BigInt(steps), true);
    dv.setBigUint64(BLOCK + CELLS, BigInt(cells), true);
    dv.setUint32(BLOCK + DEPTH_LIMIT, depth, true);
    dv.setUint32(BLOCK + HELD, 0xffffffff, true);
    const env = {
      memory,
      block: new WebAssembly.Global({ value: "i32", mutable: false }, BLOCK),
      rt_chunk: chunk,
      rt_beat: () => {},
    };
    const bench_math = { fmod: (x, y) => x % y };
    const inst = new WebAssembly.Instance(mod, { env, bench_math });
    const status = inst.exports["entry$main"](call.base, call.res_at);
    const d = new DataView(memory.buffer);
    const errs = [];
    if (status !== call.code) errs.push(`status ${status} want ${call.code}`);
    const kind = d.getUint32(BLOCK + TRAP_KIND, true), site = d.getUint32(BLOCK + TRAP_SITE, true);
    if (call.code === 2 && (kind !== call.kind || site !== call.site)) errs.push(`trap ${kind},${site} want ${call.kind},${call.site}`);
    if (call.code !== 2 && kind !== 0) errs.push(`a trap recorded: ${kind}`);
    const used = (budget, at) => BigInt.asUintN(64, BigInt(budget) - d.getBigUint64(BLOCK + at, true));
    if (used(steps, STEPS) !== BigInt(call.steps)) errs.push(`steps ${used(steps, STEPS)} want ${call.steps}`);
    if (used(cells, CELLS) !== BigInt(call.cells)) errs.push(`cells ${used(cells, CELLS)} want ${call.cells}`);
    if (d.getUint32(BLOCK + PEAK, true) !== call.peak) errs.push(`peak ${d.getUint32(BLOCK + PEAK, true)} want ${call.peak}`);
    if (call.code !== 2) {
      const got = Buffer.from(memory.buffer, call.res_at, call.res_len).toString("hex");
      if (got !== call.result) errs.push(`result ${got} want ${call.result}`);
    }
    if (errs.length) { bad++; console.log("DIFF", c.name, call.budget, errs.join("; ")); } else ok++;
  }
}
console.log(`programs ${cases.length}, validated ${validated}; calls ok ${ok}, differ ${bad}`);
process.exit(bad ? 1 : 0);
