// Times the page core's chunk lookup (crates/wb-wasm/src/compiled.rs `find`) on a large heap of small
// objects: a ticking Program whose state is N small inner arrays, hashed after every step, so the
// host reads the whole heap through `Backend::load`/`read_block` each step. See README.md.
//
//   node scripts/chunk-lookup/chunk-lookup.mjs --wasm <runner.wasm> [--n 60000,240000] [--samples 7] [--inner 8]
//
// Per-step cost = (time to T 0.03 s, 4 steps) - (time to T 0, 1 step), over 3 steps; init, compile and the
// first hash cancel in the difference.

import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { coreImports } from "../../web/compiled.js";
import { wasmMode } from "../interp-speed/wasm-mode.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const args = process.argv.slice(2);
const MODE = wasmMode(args);
const flag = (name, dflt) => {
  const i = args.indexOf(name);
  return i < 0 ? dflt : args[i + 1];
};
const WASM = flag("--wasm", join(root, "target/interp-speed/wasm32-unknown-unknown/release/interp_speed_wasm_runner.wasm"));
const SAMPLES = Number(flag("--samples", "7"));
const INNER = Number(flag("--inner", "8"));
const SIZES = flag("--n", "60000,240000").split(",").map(Number);
const HASH = flag("--hash-every", "step");
const ENGINE = flag("--engine", "wasm");

const median = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  return s.length % 2 ? s[(s.length - 1) / 2] : (s[s.length / 2 - 1] + s[s.length / 2]) / 2;
};

const program = (n) => `bench 1
pub builder Holder { }
record State { out n: int = 0, data: [[f64]] = [[f64]]() }
pub language Holder {
  fn clock(p: Holder) -> Clock { return .tick(seconds: 0.01) }
  fn init(p: Holder) -> State {
    var d = [[f64]]()
    for i in 0..<${n} {
      var inner = [f64]()
      for j in 0..<${INNER} { inner.push(0.5) }
      d.push(inner)
    }
    return State(n: 0, data: d)
  }
  fn step(st: inout State, p: Holder, t: Time) { st.n += 1 }
  fn text(st: State, p: Holder) -> String { return "n {st.n}" }
}
pub let holder = Holder()
`;

const module = new WebAssembly.Module(readFileSync(WASM));
function newRunner() {
  const box = {};
  box.x = new WebAssembly.Instance(module, coreImports(() => box.x)).exports;
  return box;
}
function play(box, src, until) {
  const argv = ["bench", "play", "f.bench", "--program", "holder", "--until", String(until), "--last", "--engine", ENGINE, "--hash-every", HASH];
  const req = new TextEncoder().encode([...argv, src].join("\0"));
  const p = box.x.alloc(req.length);
  new Uint8Array(box.x.memory.buffer, p, req.length).set(req);
  const t0 = process.hrtime.bigint();
  const n = Number(box.x.run(p, req.length));
  const ms = Number(process.hrtime.bigint() - t0) / 1e6;
  const text = new TextDecoder().decode(new Uint8Array(box.x.memory.buffer, box.x.out_ptr(), Math.abs(n)));
  if (n < 0) throw new Error(text);
  const note = new TextDecoder().decode(new Uint8Array(box.x.memory.buffer, box.x.note_ptr(), box.x.note_len())).trim();
  if (ENGINE !== "tree" && /fall|interpreted/i.test(note)) throw new Error(`fell back: ${note}`);
  return { ms, text };
}

console.log(`chunk-lookup: ${WASM}, runner ${MODE}, engine ${ENGINE}, ${SAMPLES} samples, ${INNER} f64 per inner array, hash-every ${HASH}`);
for (const n of SIZES) {
  const src = program(n);
  const box = newRunner();
  const small = [], large = [];
  let last = "";
  for (let i = 0; i < SAMPLES + 1; i++) {
    const a = play(box, src, 0);
    const b = play(box, src, 0.03);
    if (i === 0) continue; // the first pair compiles
    small.push(a.ms);
    large.push(b.ms);
    last = b.text.trim().split("\n").pop();
  }
  const per = small.map((s, i) => (large[i] - s) / 3);
  console.log(`n=${n}: step ${median(per).toFixed(2)} ms median (min ${Math.min(...per).toFixed(2)}, max ${Math.max(...per).toFixed(2)}); T0 run ${median(small).toFixed(0)} ms; ${last}`);
}
