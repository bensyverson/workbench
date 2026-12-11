// @ts-nocheck
// ms per step of one Program's compiled hooks in wasm under V8: `wb bench play --engine wasm --hash-every end` in the
// wasm runner at 30 and 120 steps; the difference of the median wall times over the difference in steps. Views are not
// run. `node --no-liftoff scripts/interp-speed/program-step.mjs <program>:<steps per second>:<file.bench>[:<package dir>] ...`
// (build the runner first: README.md).
import { readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import { coreImports } from "../../web/compiled.js";

const WASM = fileURLToPath(new URL("../../target/interp-speed/wasm32-unknown-unknown/release/interp_speed_wasm_runner.wasm", import.meta.url));
const module = new WebAssembly.Module(readFileSync(WASM));
const median = (xs) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)];

const put = (x, bytes) => {
  const p = x.alloc(bytes.length);
  new Uint8Array(x.memory.buffer, p, bytes.length).set(bytes);
  return p;
};

for (const spec of process.argv.slice(2)) {
  const [program, rate, file, pkgDir] = spec.split(":");
  const box = {};
  box.x = new WebAssembly.Instance(module, coreImports(() => box.x)).exports;
  if (pkgDir) {
    const pkg = basename(pkgDir);
    const body = readFileSync(join(pkgDir, `${pkg}.bench`), "utf8");
    const req = new TextEncoder().encode(`package:${pkg}\0${pkg}.bench\0${body}\u0001`);
    box.x.set_sources(put(box.x, req), req.length);
  }
  const src = readFileSync(file, "utf8");
  const run = (until) => {
    const argv = ["bench", "play", "f.bench", "--program", program, "--until", until, "--last", "--engine", "wasm", "--hash-every", "end", src];
    const req = new TextEncoder().encode(argv.join("\0"));
    const p = put(box.x, req);
    const t0 = process.hrtime.bigint();
    const n = Number(box.x.run(p, req.length));
    const ms = Number(process.hrtime.bigint() - t0) / 1e6;
    const text = new TextDecoder().decode(new Uint8Array(box.x.memory.buffer, box.x.out_ptr(), Math.abs(n)));
    const note = new TextDecoder().decode(new Uint8Array(box.x.memory.buffer, box.x.note_ptr(), box.x.note_len()));
    if (n < 0 || /fell back|not compiled|interpreted/i.test(note)) throw new Error(`${file}: ${text} ${note}`);
    return { ms, steps: Number(text.match(/: (\d+) steps/)[1]) };
  };
  run("1/2"); // compiles; not timed
  const small = [], large = [];
  let a, b;
  for (let i = 0; i < 9; i++) {
    a = run(`30/${rate}`);
    b = run(`120/${rate}`);
    small.push(a.ms);
    large.push(b.ms);
  }
  const per = (median(large) - median(small)) / (b.steps - a.steps);
  console.log(`${file} ${program}: ${per.toFixed(2)} ms/step (steps ${a.steps} and ${b.steps}; medians ${median(small).toFixed(0)} and ${median(large).toFixed(0)} ms)`);
}
