// Times a Program's hooks through wb-run's engines inside the interp-speed wasm runner (`wb bench play`
// in wasm, in node's V8): the per-step cost, the hash's cost by state size, the audio block's cost,
// and a hook program's compile time by phase. See README.md ("step-time.mjs").
//
//   node scripts/interp-speed/step-time.mjs steps   [--samples N] [--engines tree,ir,lir,wasm] [--sizes 8,1280,131072] [--hash-every step|checkpoints|end]
//   node scripts/interp-speed/step-time.mjs fm      [--samples N] [--engines ...]
//   node scripts/interp-speed/step-time.mjs fmsynth [--samples N] [--engines ...] [--voices N] [--program NAME] [--wb PATH]   (examples/fm-synth, keys held; runner and native rows)
//   node scripts/interp-speed/step-time.mjs compile [--samples N] [--liftoff]
//   node scripts/interp-speed/step-time.mjs legs    [--repeat N] [--leg <name part>] [--engines ...] [--liftoff]   (the stage 2 legs' parity scripts, warm)
//
// Method: a run's wall time at two step counts; the difference over the difference in steps is the
// per-step cost (build, compile, `init` and the state's first hash drop out in the fixed part). The
// `compile` mode runs each program's `init` only in a fresh runner instance per sample (so the
// compiler's cache is empty) and prices the phases by differences between engines.

import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { coreImports } from "../../web/compiled.js";
import { wasmMode } from "./wasm-mode.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "../..");
const args = process.argv.slice(2);
const MODE = wasmMode(args);
const flag = (name, dflt) => {
  const i = args.indexOf(name);
  return i < 0 ? dflt : args[i + 1];
};
const cmd = args[0];
const SAMPLES = Number(flag("--samples", "7"));
const ENGINES = flag("--engines", "tree,ir,lir,wasm").split(",");
const HASH_EVERY = flag("--hash-every", null);
const WASM = flag("--wasm", join(root, "target/interp-speed/wasm32-unknown-unknown/release/interp_speed_wasm_runner.wasm"));

const median = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  return s.length % 2 ? s[(s.length - 1) / 2] : (s[s.length / 2 - 1] + s[s.length / 2]) / 2;
};
const spread = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  return (s[Math.floor(s.length * 0.75)] - s[Math.floor(s.length * 0.25)]) / median(xs);
};

// ---- the runner ----

const module = new WebAssembly.Module(readFileSync(WASM));

/** A fresh runner instance (an empty compiler cache); `instantiateMs` sums the core's instantiate import. */
function newRunner() {
  const box = { instantiateMs: 0, instantiates: 0, moduleBytes: 0 };
  const imports = coreImports(() => box.x);
  const inner = imports.env.instantiate;
  imports.env.instantiate = (ptr, len, block) => {
    const t0 = process.hrtime.bigint();
    const r = inner(ptr, len, block);
    box.instantiateMs += Number(process.hrtime.bigint() - t0) / 1e6;
    box.instantiates += 1;
    box.moduleBytes += len;
    return r;
  };
  box.x = new WebAssembly.Instance(module, imports).exports;
  return box;
}

function setSources(box, records) {
  const text = records.map(([k, n, b]) => `${k}\0${n}\0${b}\u0001`).join("");
  const req = new TextEncoder().encode(text);
  const p = box.x.alloc(req.length);
  new Uint8Array(box.x.memory.buffer, p, req.length).set(req);
  box.x.set_sources(p, req.length);
}

/** `wb <argv> <entry text>` in the runner: wall ms, stdout, and the fallback note. */
function run(box, argv, entry) {
  const req = new TextEncoder().encode([...argv, entry].join("\0"));
  const p = box.x.alloc(req.length);
  new Uint8Array(box.x.memory.buffer, p, req.length).set(req);
  const t0 = process.hrtime.bigint();
  const n = Number(box.x.run(p, req.length));
  const ms = Number(process.hrtime.bigint() - t0) / 1e6;
  const text = new TextDecoder().decode(new Uint8Array(box.x.memory.buffer, box.x.out_ptr(), Math.abs(n)));
  if (n < 0) throw new Error(`${argv.join(" ")}: ${text}`);
  const note = new TextDecoder().decode(new Uint8Array(box.x.memory.buffer, box.x.note_ptr(), box.x.note_len())).trim();
  return { ms, text, note };
}

const play = (box, src, program, until, engine, extra = []) => {
  const r = run(box, ["bench", "play", "f.bench", "--program", program, "--until", String(until), "--last", "--engine", engine, ...extra], src);
  // A row that fell back would time the wrong engine under this label.
  if (engine !== "tree" && /falls? back|fell back|not compiled|interpreted/i.test(r.note)) throw new Error(`${engine} fell back: ${r.note}`);
  return r;
};

// ---- the programs ----

/** A ticking Program holding a list of `size` f64 in its state; each step bumps a counter only. */
const stateProgram = (size) => `bench 1
pub builder Holder { }
record State { out n: int = 0, data: [f64] = [f64]() }
pub language Holder {
  fn clock(p: Holder) -> Clock { return .tick(seconds: 0.01) }
  fn init(p: Holder) -> State {
    var d = [f64]()
    for i in 0..<${size} { d.push(0.5) }
    return State(n: 0, data: d)
  }
  fn step(st: inout State, p: Holder, t: Time) { st.n += 1 }
  fn text(st: State, p: Holder) -> String { return "n {st.n}" }
}
pub let holder = Holder()
`;

/** An FM-shaped Program: each step renders `block` samples through a four-operator chain with feedback into its state. */
const fmProgram = (block, seconds) => `bench 1
pub builder Synth { r1: f64 = 2.0, r2: f64 = 3.0, r3: f64 = 0.5, index: f64 = 1.5 }
record State { out n: int = 0, ph: [f64] = [0.0, 0.0, 0.0, 0.0], fb: f64 = 0.0, block: [f64] = [f64](), peak: f64 = 0.0 }
pub language Synth {
  fn clock(p: Synth) -> Clock { return .tick(seconds: ${seconds}) }
  fn init(p: Synth) -> State { return State() }
  fn step(st: inout State, p: Synth, t: Time) {
    var out = [f64]()
    for _ in 0..<${block} {
      let a = sin(st.ph[3] + st.fb * 0.3)
      let b = sin(st.ph[2] + a * p.index)
      let c = sin(st.ph[1] + b * p.index)
      let d = sin(st.ph[0] + c * p.index)
      st.fb = d
      out.push(d)
      if d > st.peak { st.peak = d }
      st.ph[0] += 0.05
      st.ph[1] += 0.05 * p.r1
      st.ph[2] += 0.05 * p.r2
      st.ph[3] += 0.05 * p.r3
    }
    st.block = out
    st.n += 1
  }
  fn text(st: State, p: Synth) -> String { return "block {st.n} peak {st.peak:.4}" }
}
pub let synth = Synth()
`;

const slice = (text, name) => {
  const m = new RegExp(`pub const ${name}: &str = r#"([\\s\\S]*?)"#;`).exec(text);
  if (!m) throw new Error(`no const ${name}`);
  return m[1];
};
const parity = readFileSync(join(root, "crates/wb-run/tests/parity/mod.rs"), "utf8");
const seeded = readFileSync(join(root, "crates/wb-run/tests/seeded/mod.rs"), "utf8");

function legSources(name) {
  const dir = join(root, "scripts/bench-pkg-dogfood/legs", name);
  const fs = require_fs();
  const recs = [];
  for (const f of fs.readdirSync(dir).filter((f) => f.endsWith(".bench"))) recs.push(["file", f, fs.readFileSync(join(dir, f), "utf8")]);
  if (fs.existsSync(join(dir, "data"))) for (const f of fs.readdirSync(join(dir, "data"))) recs.push(["data", `data/${f}`, fs.readFileSync(join(dir, "data", f), "utf8")]);
  if (fs.existsSync(join(dir, "packages")))
    for (const p of fs.readdirSync(join(dir, "packages")))
      for (const f of fs.readdirSync(join(dir, "packages", p)).filter((f) => f.endsWith(".bench"))) recs.push([`package:${p}`, f, fs.readFileSync(join(dir, "packages", p, f), "utf8")]);
  return { recs, entry: (e) => fs.readFileSync(join(dir, e), "utf8") };
}
import * as fsAll from "node:fs";
function require_fs() {
  return fsAll;
}

/** The hook programs: name, entry text, the program, the extra sources, the log to run (null: `init` and the tick's first step only). */
function hookPrograms() {
  const out = [
    { name: "minimal (holder, 8 items)", src: stateProgram(8), program: "holder", recs: [] },
    { name: "fm-voices (parity fixture)", src: "bench 1\n" + slice(parity, "FM_VOICES"), program: "mgr", recs: [] },
    { name: "fm-synth (parity fixture, 16 samples)", src: "bench 1\n" + slice(parity, "FM_SYNTH").replace(/^\n/, ""), program: "synth", recs: [] },
    { name: "fm 4-op block of 128", src: fmProgram(128, 0.0026), program: "synth", recs: [] },
    { name: "seeded (walker)", src: slice(seeded.replace("pub const SOURCE: &str", "pub const SOURCE: &str"), "SOURCE"), program: "walker", recs: [] },
  ];
  for (const [leg, entry, program] of [
    ["langplay-sonnet", "playground.bench", "lisp"],
    ["langplay-haiku", "playground.bench", "playground"],
    ["data-sonnet", "sales.bench", "sales"],
    ["data-haiku", "sales.bench", "sales"],
  ]) {
    const l = legSources(leg);
    out.push({ name: `${leg} (${program})`, src: l.entry(entry), program, recs: l.recs });
  }
  return out;
}

// ---- modes ----

function perStep(label, src, program, t1, t2, steps1, steps2, extra = []) {
  const rows = [];
  for (const engine of ENGINES) {
    const small = [];
    const large = [];
    let hashOk = null;
    for (let i = 0; i < SAMPLES; i++) {
      const box = newRunner();
      small.push(play(box, src, program, t1, engine, extra).ms);
      const b = play(box, src, program, t2, engine, extra);
      large.push(b.ms);
      hashOk = b.text.split("\n").filter((l) => /hash/.test(l)).pop();
    }
    const us = ((median(large) - median(small)) * 1000) / (steps2 - steps1);
    rows.push({ engine, us, fixedMs: median(small), spread: spread(large), last: hashOk });
  }
  console.log(`${label}  (steps ${steps1} -> ${steps2})`);
  for (const r of rows) console.log(`  ${r.engine.padEnd(5)} ${r.us.toFixed(2).padStart(10)} us/step   fixed ${r.fixedMs.toFixed(1)} ms   spread ${(r.spread * 100).toFixed(0)}%   ${r.last ?? ""}`);
  const hashes = new Set(rows.map((r) => r.last));
  console.log(hashes.size === 1 ? "  final step's hash line: equal on every engine" : `  HASH LINES DIFFER: ${[...hashes].join(" | ")}`);
}

console.log(`step-time ${cmd}: ${SAMPLES} samples, engines ${ENGINES.join(",")}, runner ${MODE}`);

if (cmd === "steps") {
  // 0.01 s tick: until 5 s is 501 steps (the tick at 0 included), until 25 s is 2501.
  const only = flag("--sizes", null)?.split(",").map(Number);
  for (const [label, size] of [["minimal, state 8 items (64 B)", 8], ["state 1,280 f64 (10 KB)", 1280], ["state 131,072 f64 (1 MB)", 131072]]) {
    if (only && !only.includes(size)) continue;
    const big = size >= 100000;
    const [t1, t2] = big ? [1, 5] : [5, 25];
    perStep(`holder: ${label}`, stateProgram(size), "holder", t1, t2, t1 * 100 + 1, t2 * 100 + 1, HASH_EVERY ? ["--hash-every", HASH_EVERY] : []);
  }
} else if (cmd === "fm") {
  // The block's samples per step, at 48 kHz: the tick period is block/48000 s, so one second of
  // audio is 48000/block steps. Runs 1 s and 5 s of audio.
  for (const block of [16, 64, 128, 512]) {
    const seconds = `${block}.0 / 48000.0`;
    const steps = (s) => Math.floor((s * 48000) / block) + 1;
    perStep(`fm 4-op, ${block} samples per step`, fmProgram(block, seconds), "synth", 1, 5, steps(1), steps(5));
  }
} else if (cmd === "compile") {
  // The compiler caches by the program's shape (bench-wasm's README, "Cache"), so a second run in the same runner instance skips
  // everything after IR lowering (LIR lowering, encoding, instantiating); cold minus warm prices those.
  console.log("program | tree run | wasm cold | wasm warm | cold - warm (LIR lowering + encode + instantiate) | of it instantiate | modules, bytes | IR-run (ir engine, cold)");
  for (const prog of hookPrograms()) {
    const cold = [], warm = [], tree = [], ir = [], inst = [];
    let mod = { n: 0, bytes: 0 };
    let warn = "";
    for (let i = 0; i < SAMPLES; i++) {
      try {
        const t = newRunner();
        if (prog.recs.length) setSources(t, prog.recs);
        tree.push(play(t, prog.src, prog.program, 0, "tree").ms);
        const r = newRunner();
        if (prog.recs.length) setSources(r, prog.recs);
        ir.push(play(r, prog.src, prog.program, 0, "ir").ms);
        const box = newRunner();
        if (prog.recs.length) setSources(box, prog.recs);
        cold.push(play(box, prog.src, prog.program, 0, "wasm").ms);
        inst.push(box.instantiateMs);
        mod = { n: box.instantiates, bytes: box.moduleBytes };
        warm.push(play(box, prog.src, prog.program, 0, "wasm").ms);
      } catch (e) {
        warn = String(e.message).split("\n")[0].slice(0, 120);
        break;
      }
    }
    if (warn) { console.log(prog.name + " | NOTE " + warn); continue; }
    const d = cold.map((c, i) => c - warm[i]);
    console.log([prog.name, median(tree).toFixed(2), median(cold).toFixed(2), median(warm).toFixed(2), median(d).toFixed(2), median(inst).toFixed(3), mod.n + ", " + mod.bytes, median(ir).toFixed(2)].join(" | "));
  }
  console.log("(ms; medians of " + SAMPLES + " fresh-instance runs, init only)");
} else if (cmd === "legs") {
  // The parity script of crates/wb-run/tests/parity/mod.rs (playground, data) as a log, run to 3 s.
  const ev = (T, name, value) => ({ T, kind: "event", name, value });
  const playground = (program) => ({ format: "wb-run-log", program, seed: 0, inputs: [
    ev("1/2", "pick", { language: "logic", example: 2 }), ev("1/1", "select", { node: 1 }), ev("3/2", "depth", { levels: 3 }), ev("2/1", "grammar", { text: "x <- 'y'" }),
    ...Array.from({ length: 10 }, (_, k) => ev("5/2", "source", { text: `(+ ${k + 1} 1)` })) ] });
  const data = { format: "wb-run-log", program: "sales", seed: 0, inputs: [
    { T: "1/2", kind: "param", name: "minUnits", value: 120 }, ev("1/1", "pick", { table: "big", row: 4 }), { T: "3/2", kind: "param", name: "minUnits", value: 10 },
    ev("2/1", "pick", { table: "monthly", row: 3 }), ev("2/1", "pick", { table: "monthly", row: 1 }) ] };
  const REPEAT = Number(flag("--repeat", "20"));
  for (const prog of hookPrograms().filter((p) => /^(langplay|data)/.test(p.name) && p.name.includes(flag("--leg", "")))) {
    const log = prog.program === "sales" ? data : playground(prog.program);
    const recs = [...prog.recs, ["data", "log.json", JSON.stringify(log)]];
    console.log(prog.name + " (the parity script, to 3 s): ms per run, median of " + REPEAT + " warm runs after one cold");
    let last = null;
    for (const engine of ENGINES) {
      const box = newRunner();
      setSources(box, recs);
      const go = () => run(box, ["bench", "play", "f.bench", "log.json", "--until", "3", "--last", "--engine", engine], prog.src);
      const cold = go();
      if (engine !== "tree" && cold.note) throw new Error(engine + " fell back: " + cold.note);
      const xs = [];
      for (let i = 0; i < REPEAT; i++) xs.push(go().ms);
      const lines = cold.text.split("\n").filter((l) => /^@|ran to/.test(l));
      console.log("  " + engine.padEnd(5) + " cold " + cold.ms.toFixed(1).padStart(8) + "  warm " + median(xs).toFixed(2).padStart(8) + " (spread " + (spread(xs) * 100).toFixed(0) + "%)  " + lines.slice(-2).join(" / ").slice(0, 110));
      last = last ?? lines.join("|");
      if (lines.join("|") !== last) console.log("  DIFFERENT LAST STEP LINES");
    }
  }
} else if (cmd === "fmsynth") {
  // examples/fm-synth (the `fm` package) with --voices keys held from 0: ms of work per second of
  // audio, from runs to 1 s and 3 s, in the runner (every engine) and natively (`--wb`, not wasm).
  const VOICES = Number(flag("--voices", "6"));
  const PROGRAM = flag("--program", "epiano");
  const dir = join(root, "examples/fm-synth");
  const pkg = join(dir, "packages/fm");
  const keys = Array.from({ length: VOICES }, (_, k) => ({ T: "0", kind: "event", name: "keys", value: { index: 48 + 3 * k, on: true, velocity: 0.8 } }));
  const log = { format: "wb-run-log", program: PROGRAM, seed: 0, inputs: keys };
  const recs = [
    ...fsAll.readdirSync(pkg).filter((f) => f.endsWith(".bench")).map((f) => ["package:fm", f, fsAll.readFileSync(join(pkg, f), "utf8")]),
    ["data", "log.json", JSON.stringify(log)],
  ];
  const src = fsAll.readFileSync(join(dir, "fm-synth.bench"), "utf8");
  const [t1, t2] = [1, 3];
  console.log(`fm-synth ${PROGRAM}, ${VOICES} keys held: ms of work per second of audio (runs to ${t1} s and ${t2} s, medians of ${SAMPLES})`);
  const lastLine = (text) => text.split("\n").filter((l) => /^@/.test(l)).pop()?.slice(0, 90) ?? "";
  const rows = [];
  for (const engine of ENGINES) {
    const small = [], large = [];
    let last = "";
    for (let i = 0; i < SAMPLES; i++) {
      const box = newRunner();
      setSources(box, recs);
      const go = (u) => {
        const r = run(box, ["bench", "play", "f.bench", "log.json", "--until", String(u), "--last", "--engine", engine], src);
        if (engine !== "tree" && r.note) throw new Error(`${engine} fell back: ${r.note}`);
        return r;
      };
      small.push(go(t1).ms);
      const b = go(t2);
      large.push(b.ms);
      last = lastLine(b.text);
    }
    rows.push({ label: `wasm runner ${engine}`, ms: (median(large) - median(small)) / (t2 - t1), spread: spread(large), last });
  }
  const WB = flag("--wb", join(root, "target/release/wb"));
  if (fsAll.existsSync(WB)) {
    const { execFileSync } = await import("node:child_process");
    const logPath = join(fsAll.mkdtempSync(join((await import("node:os")).tmpdir(), "fmsynth-")), "log.json");
    fsAll.writeFileSync(logPath, JSON.stringify(log));
    for (const engine of ENGINES.filter((e) => e !== "wasm")) {
      const small = [], large = [];
      let last = "";
      for (let i = 0; i < SAMPLES; i++) {
        const go = (u) => {
          const t0 = process.hrtime.bigint();
          const text = execFileSync(WB, ["bench", "play", join(dir, "fm-synth.bench"), logPath, "--until", String(u), "--last", "--engine", engine], { encoding: "utf8" });
          return { ms: Number(process.hrtime.bigint() - t0) / 1e6, text };
        };
        small.push(go(t1).ms);
        const b = go(t2);
        large.push(b.ms);
        last = lastLine(b.text);
      }
      rows.push({ label: `native ${engine}`, ms: (median(large) - median(small)) / (t2 - t1), spread: spread(large), last });
    }
  }
  for (const r of rows) console.log(`  ${r.label.padEnd(18)} ${r.ms.toFixed(0).padStart(7)} ms/s audio   spread ${(r.spread * 100).toFixed(0)}%   ${r.last}`);
  const hashes = new Set(rows.map((r) => r.last));
  console.log(hashes.size === 1 ? "  final step's line: equal on every engine" : `  FINAL LINES DIFFER: ${[...hashes].join(" | ")}`);
  // What opening the run costs (build, lower, compile, `init`, no step): a fresh runner, the same text again
  // (the compiler's cache), and the text with one number of the patch changed (what a slider's commit gives).
  const edited = src.replace(/gain: 0\.4,/, "gain: 0.41,");
  if (edited === src) throw new Error("fm-synth.bench has no `gain: 0.4,` to edit");
  console.log("  open to T 0 (ms, medians): engine | fresh runner | same text again | one number edited");
  for (const engine of ENGINES.filter((e) => e === "tree" || e === "wasm")) {
    const cold = [], again = [], edit = [];
    for (let i = 0; i < SAMPLES; i++) {
      const box = newRunner();
      setSources(box, recs);
      const go = (text) => run(box, ["bench", "play", "f.bench", "log.json", "--until", "0", "--last", "--engine", engine], text).ms;
      cold.push(go(src));
      again.push(go(src));
      edit.push(go(edited));
    }
    console.log(`    ${engine.padEnd(5)} ${median(cold).toFixed(1).padStart(8)} ${median(again).toFixed(1).padStart(8)} ${median(edit).toFixed(1).padStart(8)}`);
  }
} else {
  console.error("usage: step-time.mjs steps|fm|fmsynth|compile|legs [--samples N] [--engines tree,ir,lir,wasm] [--liftoff]");
  process.exit(2);
}
