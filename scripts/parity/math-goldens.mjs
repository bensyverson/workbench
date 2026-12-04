#!/usr/bin/env node
// Goldens for crates/bench-math: V8's Math over a seeded sample, as bit patterns.
//
//   node scripts/parity/math-goldens.mjs --sample <dir>    write the seeded sample (<dir>/<fn>.args) for the
//                                                          exact oracle in scripts/parity/math-oracle/
//   node scripts/parity/math-goldens.mjs --wasm <file>     run every golden through a wasm build
//                                                          (crates/bench-math/examples/wasm_eval.rs) and
//                                                          compare bit for bit; exit 1 on any mismatch
//   node scripts/parity/math-goldens.mjs --v8-check        cross-check: V8's Math against the goldens (which
//                                                          bench-math matches exactly). Prints the exact
//                                                          fraction per function; fails only on a result
//                                                          more than 1 ulp away. Not a gate.
//
// The goldens (crates/bench-math/tests/golden/<fn>.txt) are written by the
// oracle, not by V8: one case per line, lowercase hex u64 words, the arguments
// then the result. Every NaN is 7ff8000000000000.
import { readFileSync, writeFileSync, mkdirSync, readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import v8 from 'node:v8';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const goldenDir = join(here, '..', '..', 'crates', 'bench-math', 'tests', 'golden');
const N = 2000; // random cases per function, on top of the special values

// -- bit helpers -----------------------------------------------------------
const buf = new DataView(new ArrayBuffer(8));
const bitsOf = (x) => { buf.setFloat64(0, x); return buf.getBigUint64(0); };
const fromBits = (b) => { buf.setBigUint64(0, b); return buf.getFloat64(0); };
const hex = (x) => (Number.isNaN(x) ? 0x7ff8000000000000n : bitsOf(x)).toString(16).padStart(16, '0');
const nextUp = (x) => { const b = bitsOf(x); return x === 0 ? Number.MIN_VALUE : fromBits(x > 0 ? b + 1n : b - 1n); };
const nextDown = (x) => -nextUp(-x);

// -- seeded random (mulberry32) --------------------------------------------
function rng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const randBits = (r) => fromBits((BigInt(Math.floor(r() * 4294967296)) << 32n) | BigInt(Math.floor(r() * 4294967296)));
const uniform = (r, lo, hi) => lo + (hi - lo) * r();
const logUniform = (r, loExp, hiExp) => 2 ** uniform(r, loExp, hiExp);
const signed = (r, x) => (r() < 0.5 ? -x : x);
const ulps = (x, k) => { for (let i = 0; i < Math.abs(k); i++) x = k > 0 ? nextUp(x) : nextDown(x); return x; };

const SPECIAL = [
  0, -0, Infinity, -Infinity, NaN, 1, -1, 0.5, -0.5, 1.5, -1.5, 2, -2, 2.5, -2.5, 3, 10, -10, 0.1, 0.25, 100, 1e22, -1e22,
  Number.MIN_VALUE, -Number.MIN_VALUE, 2.2250738585072009e-308, 2.2250738585072014e-308, 1e-310, 5e-324 * 12345,
  Number.MAX_VALUE, -Number.MAX_VALUE, Number.EPSILON, 1 - Number.EPSILON / 2, 1 + Number.EPSILON,
  2 ** 52, 2 ** 53, 2 ** -27, 2 ** -28, 2 ** -29, 2 ** -54, 2 ** 31, 2 ** 32, 2 ** 63, 2 ** 64, 2 ** 1023, 2 ** -1022,
  Math.PI, -Math.PI, Math.E, Math.LN2, Math.SQRT2,
  709.782712893384, 709.7827128933841, -745.1332191019411, -745.1332191019412, 710, -746, -708.3964185322641,
  4503599627370495.5, 0.49999999999999994, -0.49999999999999994, 1.4999999999999998,
];
// Values at and around multiples of pi/2, small to huge.
const PIO2 = Math.PI / 2;
function trigPoints(r) {
  const out = [];
  for (const k of [1, 2, 3, 4, 5, 6, 7, 8, 16, 31, 32, 33, 100, 1000, 65536, 2 ** 19, 2 ** 19 + 1, 2 ** 20, 2 ** 30, 2 ** 40, 2 ** 52]) {
    const c = k * PIO2;
    for (const d of [-3, -2, -1, 0, 1, 2, 3]) { out.push(ulps(c, d), -ulps(c, d)); }
  }
  for (const x of [Math.PI / 4, 3 * Math.PI / 4, 5 * Math.PI / 4, 0.3, 0.6743316650390625, 0.78125, 0.785398163397448, 0.7853981633974483, 0.7853981633974484]) {
    out.push(x, -x, nextUp(x), nextDown(x));
  }
  for (let i = 0; i < 400; i++) out.push(signed(r, uniform(r, 0, 2 * Math.PI)));
  for (let i = 0; i < 300; i++) out.push(signed(r, logUniform(r, -30, 70)));
  for (let i = 0; i < 100; i++) out.push(signed(r, 2 ** 19 * PIO2 * uniform(r, 0.9, 1.1)));
  return out;
}

// -- the table -------------------------------------------------------------
const unary = {
  sin: (r) => [...trigPoints(r), ...Array.from({ length: N }, () => (r() < 0.2 ? randBits(r) : signed(r, logUniform(r, -40, 40))))],
  cos: (r) => [...trigPoints(r), ...Array.from({ length: N }, () => (r() < 0.2 ? randBits(r) : signed(r, logUniform(r, -40, 40))))],
  tan: (r) => [...trigPoints(r), ...Array.from({ length: N }, () => (r() < 0.2 ? randBits(r) : signed(r, logUniform(r, -40, 40))))],
  asin: (r) => Array.from({ length: N }, () => (r() < 0.1 ? randBits(r) : r() < 0.3 ? signed(r, 1 - logUniform(r, -52, 0) / 2) : signed(r, uniform(r, 0, 1)))),
  acos: (r) => Array.from({ length: N }, () => (r() < 0.1 ? randBits(r) : r() < 0.3 ? signed(r, 1 - logUniform(r, -52, 0) / 2) : signed(r, uniform(r, 0, 1)))),
  atan: (r) => Array.from({ length: N }, () => (r() < 0.2 ? randBits(r) : signed(r, logUniform(r, -40, 60)))),
  exp: (r) => Array.from({ length: N }, () => (r() < 0.1 ? randBits(r) : r() < 0.2 ? signed(r, logUniform(r, -60, 0)) : uniform(r, -746, 710))),
  log: (r) => Array.from({ length: N }, () => (r() < 0.1 ? randBits(r) : r() < 0.3 ? 1 + signed(r, logUniform(r, -52, -1)) : logUniform(r, -1074, 1023))),
  log2: (r) => Array.from({ length: N }, () => (r() < 0.1 ? randBits(r) : r() < 0.3 ? 1 + signed(r, logUniform(r, -52, -1)) : r() < 0.5 ? 2 ** Math.floor(uniform(r, -1074, 1024)) : logUniform(r, -1074, 1023))),
  log10: (r) => Array.from({ length: N }, () => (r() < 0.1 ? randBits(r) : r() < 0.3 ? 1 + signed(r, logUniform(r, -52, -1)) : r() < 0.5 ? 10 ** Math.floor(uniform(r, -323, 309)) : logUniform(r, -1074, 1023))),
  cbrt: (r) => Array.from({ length: N }, () => (r() < 0.2 ? randBits(r) : r() < 0.3 ? signed(r, Math.floor(uniform(r, 0, 2000)) ** 3) : signed(r, logUniform(r, -1074, 1023)))),
  sqrt: (r) => Array.from({ length: N }, () => (r() < 0.2 ? randBits(r) : signed(r, logUniform(r, -1074, 1023)))),
  floor: (r) => roundish(r),
  ceil: (r) => roundish(r),
  trunc: (r) => roundish(r),
  round: (r) => roundish(r), // Math.round, Bench's roundHalfUp
  sign: (r) => roundish(r),
  abs: (r) => roundish(r),
};
function roundish(r) {
  return Array.from({ length: N }, () => {
    const k = r();
    if (k < 0.15) return randBits(r);
    if (k < 0.45) return Math.floor(uniform(r, -1000, 1000)) + 0.5; // halves
    if (k < 0.55) return signed(r, 2 ** Math.floor(uniform(r, 40, 54)) + (r() < 0.5 ? 0.5 : 0));
    if (k < 0.7) return ulps(Math.floor(uniform(r, -50, 50)) + 0.5, Math.floor(uniform(r, -2, 3)));
    return signed(r, logUniform(r, -60, 60));
  });
}
const SPECIAL_POW_X = [0, -0, 1, -1, 2, -2, 0.5, -0.5, 10, -10, Infinity, -Infinity, NaN, 3, 1.5, -1.5, 0.1, 1e-300, 1e300, 1 - Number.EPSILON / 2, 1 + Number.EPSILON, Number.MIN_VALUE, Number.MAX_VALUE, Math.E, 7, 1e10];
const SPECIAL_POW_Y = [0, -0, 1, -1, 2, -2, 0.5, -0.5, 3, -3, 10, 100, -100, 0.25, 1.5, -1.5, 2.5, 1023, 1024, -1074, -1075, 1e10, -1e10, 2 ** 53, 2 ** 31, 2 ** 52 + 1, Infinity, -Infinity, NaN, 1 / 3, 0.1, 1e-300, 1e300];
function powPairs(r) {
  const out = [];
  for (const x of SPECIAL_POW_X) for (const y of SPECIAL_POW_Y) out.push([x, y]);
  for (let i = 0; i < N; i++) {
    const k = r();
    const x = r() < 0.3 ? signed(r, uniform(r, 0, 10)) : signed(r, logUniform(r, -60, 60));
    if (k < 0.3) out.push([x, Math.floor(uniform(r, -40, 41))]);
    else if (k < 0.45) out.push([x, Math.floor(uniform(r, -40, 41)) + 0.5]);
    else if (k < 0.6) out.push([logUniform(r, -3, 7), signed(r, uniform(r, 0, 5))]);
    else if (k < 0.7) out.push([ulps(1, Math.floor(uniform(r, -4, 5))), signed(r, logUniform(r, 0, 70))]);
    else if (k < 0.75) out.push([randBits(r), randBits(r)]);
    else out.push([x, signed(r, uniform(r, 0, 30))]);
  }
  return out;
}
const binary = {
  atan2: (r) => {
    const out = [];
    for (const y of SPECIAL) for (const x of [0, -0, Infinity, -Infinity, NaN, 1, -1, 2, -2, 1e-310, 1e300]) out.push([y, x]);
    for (let i = 0; i < N; i++) {
      const k = r();
      if (k < 0.1) out.push([randBits(r), randBits(r)]);
      else if (k < 0.2) out.push([signed(r, logUniform(r, -30, 30)), signed(r, logUniform(r, -30, 30))]);
      else if (k < 0.3) { const x = signed(r, logUniform(r, -5, 5)); out.push([x * 2 ** Math.floor(uniform(r, 55, 70)), x]); }
      else out.push([signed(r, uniform(r, 0, 4)), signed(r, uniform(r, 0, 4))]);
    }
    return out;
  },
  pow: powPairs,
  hypot: (r) => {
    const out = [];
    for (const a of SPECIAL) for (const b of [0, -0, Infinity, NaN, 1, 3, 4, 1e-310, 1e300, -1e300]) out.push([a, b], [b, a]);
    for (let i = 0; i < N; i++) {
      const k = r();
      if (k < 0.1) out.push([randBits(r), randBits(r)]);
      else if (k < 0.5) out.push([signed(r, uniform(r, 0, 100)), signed(r, uniform(r, 0, 100))]);
      else out.push([signed(r, logUniform(r, -500, 500)), signed(r, logUniform(r, -500, 500))]);
    }
    return out;
  },
  min: (r) => minmax(r),
  max: (r) => minmax(r),
};
function minmax(r) {
  const out = [];
  for (const a of [0, -0, NaN, Infinity, -Infinity, 1, -1]) for (const b of [0, -0, NaN, Infinity, -Infinity, 1, -1]) out.push([a, b]);
  for (let i = 0; i < N; i++) out.push([signed(r, logUniform(r, -30, 30)), signed(r, logUniform(r, -30, 30))]);
  return out;
}
const ternary = {
  hypot3: (r) => {
    const out = [];
    for (const a of [0, -0, Infinity, NaN, 1, 3, 1e-310, 1e300, 5e-324]) for (const b of [0, Infinity, NaN, 4, 1e-300]) for (const c of [0, -0, Infinity, NaN, 12, 1e300, 2]) out.push([a, b, c]);
    for (let i = 0; i < N; i++) {
      const k = r();
      if (k < 0.1) out.push([randBits(r), randBits(r), randBits(r)]);
      else if (k < 0.5) out.push([signed(r, uniform(r, 0, 100)), signed(r, uniform(r, 0, 100)), signed(r, uniform(r, 0, 100))]);
      else out.push([signed(r, logUniform(r, -500, 500)), signed(r, logUniform(r, -500, 500)), signed(r, logUniform(r, -500, 500))]);
    }
    return out;
  },
};
const evalFn = {
  sin: Math.sin, cos: Math.cos, tan: Math.tan, asin: Math.asin, acos: Math.acos, atan: Math.atan,
  exp: Math.exp, log: Math.log, log2: Math.log2, log10: Math.log10, cbrt: Math.cbrt, sqrt: Math.sqrt,
  floor: Math.floor, ceil: Math.ceil, trunc: Math.trunc, round: Math.round, sign: Math.sign, abs: Math.abs,
  atan2: Math.atan2, pow: (x, y) => Math.pow(x, y), hypot: Math.hypot, min: Math.min, max: Math.max,
  hypot3: Math.hypot,
};

// V8's default Math.pow calls the platform's std::pow (macOS libm, glibc, musl:
// three different answers in the last bit). Bench pins V8's own fdlibm pow,
// which V8 still ships behind this flag. Every other function here is V8's
// fdlibm port whatever the flag.
v8.setFlagsFromString('--no-use-std-math-pow');
const probe = Math.pow(Number('2'), Number('-0.5')); // runtime values: no constant folding
if (hex(probe) !== '3fe6a09e667f3bcc') {
  console.error(`--no-use-std-math-pow did not take effect (2 ** -0.5 gave ${hex(probe)})`);
  process.exit(2);
}

function build() {
  const files = new Map();
  let seed = 0x5eed;
  const add = (name, argLists) => files.set(`${name}.args`, argLists.map((args) => args.map(hex).join(' ')).join('\n') + '\n');
  for (const [name, gen] of Object.entries(unary)) {
    const r = rng(seed++);
    add(name, [...SPECIAL, ...gen(r)].map((x) => [x]));
  }
  for (const [name, gen] of Object.entries(binary)) add(name, gen(rng(seed++)));
  for (const [name, gen] of Object.entries(ternary)) add(name, gen(rng(seed++)));
  return files;
}

const arg = process.argv[2] ?? '';
if (arg === '--wasm') {
  const wasmPath = process.argv[3];
  if (!wasmPath) { console.error('usage: math-goldens.mjs --wasm <file.wasm>'); process.exit(2); }
  const { instance } = await WebAssembly.instantiate(readFileSync(wasmPath), {});
  const ex = instance.exports;
  const names = Object.keys(evalFn);
  let bad = 0, total = 0;
  for (const file of readdirSync(goldenDir).filter((f) => f.endsWith('.txt')).sort()) {
    const name = file.replace('.txt', '');
    const id = names.indexOf(name);
    if (id < 0) { console.error(`no wasm id for ${name}`); bad++; continue; }
    let mism = 0, n = 0;
    for (const line of readFileSync(join(goldenDir, file), 'utf8').trim().split('\n')) {
      const w = line.split(' ').map((h) => BigInt('0x' + h));
      const want = w.pop();
      const got = w.length === 1 ? ex.call1(id, w[0]) : w.length === 2 ? ex.call2(id, w[0], w[1]) : ex.call3(id, w[0], w[1], w[2]);
      let g = BigInt.asUintN(64, got);
      if (Number.isNaN(fromBits(g))) g = 0x7ff8000000000000n; // any NaN is a NaN
      n++;
      if (g !== want) { if (mism++ < 3) console.error(`${name}(${w.map((x) => x.toString(16)).join(',')}) want ${want.toString(16)} got ${g.toString(16)}`); }
    }
    total += n; bad += mism;
    console.log(`${name.padEnd(8)} ${n} cases, ${mism} mismatches`);
  }
  console.log(`wasm: ${total} cases, ${bad} mismatches`);
  process.exit(bad ? 1 : 0);
}

if (arg === '--v8-check') {
  let worst = 0n, far = 0, total = 0, exact = 0;
  const key = (b) => (b >> 63n ? ~b & 0xffffffffffffffffn : b | (1n << 63n));
  for (const file of readdirSync(goldenDir).filter((f) => f.endsWith('.txt')).sort()) {
    const name = file.replace('.txt', '');
    let n = 0, same = 0, away = 0;
    for (const line of readFileSync(join(goldenDir, file), 'utf8').trim().split('\n')) {
      const w = line.split(' ');
      const want = BigInt('0x' + w.pop());
      const got = BigInt('0x' + hex(evalFn[name](...w.map((h) => fromBits(BigInt('0x' + h))))));
      n++;
      if (got === want) { same++; continue; }
      const d = key(got) > key(want) ? key(got) - key(want) : key(want) - key(got);
      if (d > worst) worst = d;
      if (d > 1n) away++;
    }
    total += n; exact += same; far += away;
    console.log(`${name.padEnd(8)} ${n} cases, ${((100 * same) / n).toFixed(2)}% exact, ${away} over 1 ulp`);
  }
  console.log(`v8: ${total} cases, ${((100 * exact) / total).toFixed(2)}% exact, ${far} over 1 ulp, worst ${worst} ulp (node ${process.version}, ${process.arch})`);
  process.exit(far ? 1 : 0);
}

if (arg === '--sample') {
  const dir = process.argv[3];
  if (!dir) { console.error('usage: math-goldens.mjs --sample <dir>'); process.exit(2); }
  mkdirSync(dir, { recursive: true });
  const files = build();
  for (const [f, text] of files) writeFileSync(join(dir, f), text);
  console.log(`wrote ${files.size} files to ${dir}`);
  process.exit(0);
}
console.error('usage: math-goldens.mjs --sample <dir> | --wasm <file> | --v8-check');
process.exit(2);
