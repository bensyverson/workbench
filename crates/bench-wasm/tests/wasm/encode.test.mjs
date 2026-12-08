// The encoder's modules run in a real engine and agree with the bench-lir interpreter. Each case
// in tests/golden/cases.json holds a module's bytes (hex) and, per call, the arguments, the budget
// and what the interpreter gave: the status, the values, the trap record, the counts and the
// live-block and copy counters.
// The fixture is written by: BLESS_GOLDEN=1 cargo test -p bench-wasm --test it fixture
// (`cargo test -p bench-wasm` fails when the file is stale). This test fails, never skips, when it
// is missing.
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const fixturePath = fileURLToPath(new URL("../golden/cases.json", import.meta.url));
const BUILD = "BLESS_GOLDEN=1 cargo test -p bench-wasm --test it fixture";

// The run block's address and field offsets (bench-lir's run_block.rs); the stand-in core puts
// the block where the interpreter's region does.
const BLOCK = 16;
const STEPS = 0, CELLS = 8, DEPTH_LIMIT = 24, PEAK = 20, HELD = 28, TRAP_KIND = 32, TRAP_SITE = 36, LIVE = 40, COPIES = 44;
const RUN_BLOCK_SIZE = 72 + 4 * 28;
const PAGE = 65536;
const MIN_CHUNK = 64 << 10;
const align16 = (n) => (n + 15) & ~15;

// What a module may import: the core's memory and run block, the runtime's chunk, the heartbeat, and
// the host's functions of the fixture.
const ALLOWED = new Set(["env.memory", "env.block", "env.rt_chunk", "env.rt_beat", "env.host_mix", "env.host_pair"]);
// bench_rt::BEAT_STEPS: a tick beats when the steps left before it are a positive multiple of this.
const BEAT_STEPS = 1n << 16n;
// Sections an encoder module may have: types, imports, functions, exports, code.
const SECTIONS = new Set([1, 2, 3, 7, 10]);

test("the fixture exists and is in the format this test reads", () => {
  assert.ok(existsSync(fixturePath), `${fixturePath} is missing: run ${BUILD}`);
  const f = JSON.parse(readFileSync(fixturePath, "utf8"));
  assert.equal(f.format, 1);
  assert.ok(f.cases.length > 0);
});

const fixture = existsSync(fixturePath) ? JSON.parse(readFileSync(fixturePath, "utf8")) : { cases: [] };

const fromHex = (h) => Uint8Array.from(h.match(/../g) ?? [], (b) => parseInt(b, 16));

function sectionIds(bytes) {
  assert.deepEqual([...bytes.slice(0, 8)], [0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]);
  const ids = [];
  let at = 8;
  const uleb = () => {
    let v = 0, shift = 0;
    for (;;) {
      const b = bytes[at++];
      v += (b & 0x7f) * 2 ** shift;
      shift += 7;
      if (!(b & 0x80)) return v;
    }
  };
  while (at < bytes.length) {
    ids.push(bytes[at++]);
    const len = uleb();
    at += len;
  }
  assert.equal(at, bytes.length);
  return ids;
}

function bitsOf(type, v) {
  const dv = new DataView(new ArrayBuffer(8));
  if (type === "f32") { dv.setFloat32(0, v); return dv.getUint32(0).toString(16).padStart(8, "0"); }
  dv.setFloat64(0, v);
  return dv.getBigUint64(0).toString(16).padStart(16, "0");
}

function fromBits(type, hex) {
  const dv = new DataView(new ArrayBuffer(8));
  if (type === "f32") { dv.setUint32(0, parseInt(hex, 16)); return dv.getFloat32(0); }
  dv.setBigUint64(0, BigInt("0x" + hex));
  return dv.getFloat64(0);
}

const isNaNBits = (type, hex) => {
  const v = fromBits(type, hex);
  return Number.isNaN(v);
};

function toJs([type, v]) {
  switch (type) {
    case "i32": return Number(v);
    case "i64": return BigInt(v);
    default: return fromBits(type, v);
  }
}

function expectSame(got, [type, v], where) {
  switch (type) {
    case "i32": return assert.equal(got | 0, Number(v), where);
    case "i64": return assert.equal(BigInt.asIntN(64, got), BigInt(v), where);
    default:
      // A NaN's payload is the engine's to choose; every other float is compared bit for bit.
      if (isNaNBits(type, v)) return assert.ok(Number.isNaN(got), `${where}: want a NaN, got ${got}`);
      return assert.equal(bitsOf(type, got), v, where);
  }
}

// The stand-in core: a memory with the run block set for the budget, a bump `rt_chunk`, and the
// host functions the fixture's programs import (the same arithmetic the interpreter's host does).
function core(budget) {
  const memory = new WebAssembly.Memory({ initial: 2 });
  let top = align16(BLOCK + RUN_BLOCK_SIZE);
  const dv = () => new DataView(memory.buffer);
  dv().setBigUint64(BLOCK + STEPS, BigInt(budget.steps), true);
  dv().setBigUint64(BLOCK + CELLS, BigInt(budget.cells), true);
  dv().setUint32(BLOCK + DEPTH_LIMIT, budget.depth, true);
  dv().setUint32(BLOCK + HELD, 0xffffffff, true);
  const rt_chunk = (min) => {
    const len = align16(Math.max(min >>> 0, MIN_CHUNK));
    const at = align16(top);
    top = at + len;
    if (top > memory.buffer.byteLength) memory.grow(Math.ceil((top - memory.buffer.byteLength) / PAGE));
    return at;
  };
  const env = {
    memory,
    block: new WebAssembly.Global({ value: "i32", mutable: false }, BLOCK),
    rt_chunk,
    rt_beat: () => { world.beats++; },
    host_mix: (a, b) => a * 2 + b,
    host_pair: (x) => [(x + 1) | 0, Math.imul(x, 2)],
  };
  const world = { memory, env, dv, beats: 0 };
  return world;
}

/** The beats a run of `steps` ticks from `budget` steps left makes: the positive multiples of `BEAT_STEPS` it ticked from. */
function beatsOf(budget, steps) {
  const top = BigInt(budget);
  const low = top - BigInt(steps);
  return Number(top / BEAT_STEPS - (low > 0n ? low : 0n) / BEAT_STEPS);
}

for (const c of fixture.cases) {
  test(`${c.name}: validates, imports only what it documents, and agrees with the interpreter`, () => {
    const bytes = fromHex(c.hex);
    assert.ok(WebAssembly.validate(bytes), "WebAssembly.validate");
    const mod = new WebAssembly.Module(bytes);
    for (const i of WebAssembly.Module.imports(mod)) {
      assert.ok(ALLOWED.has(`${i.module}.${i.name}`), `an undocumented import ${i.module}.${i.name}`);
    }
    const names = WebAssembly.Module.imports(mod).map((i) => `${i.module}.${i.name}`);
    assert.deepEqual(names.slice(0, 2), ["env.memory", "env.block"]);
    for (const id of sectionIds(bytes)) assert.ok(SECTIONS.has(id), `section ${id}: a memory, table, global, start, element or data section`);
    assert.ok(c.calls.length > 0);

    c.calls.forEach((call, n) => {
      const where = `${c.name} call ${n} ${call.func}(${call.args.map((a) => a[1]).join(", ")}) budget ${JSON.stringify(call.budget)}`;
      const world = core(call.budget);
      const inst = new WebAssembly.Instance(mod, { env: world.env });
      let out = inst.exports[call.func](...call.args.map(toJs));
      out = out === undefined ? [] : Array.isArray(out) ? out : [out];
      const e = call.expect;
      let values = out;
      if (call.status) {
        assert.equal(out[0], e.code, `${where}: status`);
        values = out.slice(1);
      } else {
        assert.equal(e.code, 0, where);
      }
      const dv = world.dv();
      const kind = dv.getUint32(BLOCK + TRAP_KIND, true);
      const site = dv.getUint32(BLOCK + TRAP_SITE, true);
      if (e.code === 2) {
        assert.deepEqual([kind, site], e.trap, `${where}: trap record`);
      } else {
        assert.equal(kind, 0, `${where}: no trap recorded`);
        assert.equal(values.length, e.values.length, `${where}: result count`);
        e.values.forEach((want, i) => expectSame(values[i], want, `${where}: result ${i}`));
      }
      const mod64 = (x) => BigInt.asUintN(64, x);
      assert.equal(mod64(BigInt(call.budget.steps) - dv.getBigUint64(BLOCK + STEPS, true)), BigInt(e.steps), `${where}: steps`);
      assert.equal(mod64(BigInt(call.budget.cells) - dv.getBigUint64(BLOCK + CELLS, true)), BigInt(e.cells), `${where}: cells`);
      assert.equal(dv.getUint32(BLOCK + PEAK, true), e.peak, `${where}: peak depth`);
      assert.equal(dv.getUint32(BLOCK + LIVE, true), e.live, `${where}: live blocks`);
      assert.equal(dv.getUint32(BLOCK + COPIES, true), e.copies, `${where}: copies`);
      assert.equal(world.beats, beatsOf(call.budget.steps, e.steps), `${where}: heartbeats`);
    });
  });
}
