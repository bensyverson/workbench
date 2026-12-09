# A native wasm runtime for compiled Bench, measured: wasmi on the interp-speed workloads

*2026-12-09, leaf `OymukS` (wasmi82). Tree at `527700af`; a throwaway crate outside the repo (its source is below); nothing in the repo changed but this document. macOS, M5 Pro dev machine, 18 cores, shared with other agents' builds (load averages 5.7 to 6.6 during the timings, 13 during the wasmtime build; every figure here moves 10 to 15% with load, see the two wasmi passes). Not measured on the M1 Air.*

## The question

Compiled Bench (bench-lir lowered to a wasm module by bench-wasm) runs at about plain-JS speed, but only where V8 hosts the module (node, the browser). Native code (`wb`, the Rust tests) has no wasm host: `wb bench run --engine wasm` answers exit 5 and the tree walker runs, about 30x slower than the compiled engine ([the interp-speed README](../scripts/interp-speed/README.md)). Should the kit add a native wasm runtime as a dependency, and what would it buy? This measures **wasmi 2.0.5** (a pure-Rust interpreter) on the four interp-speed workloads and prices **wasmtime 52.0.0-rc.1** (a JIT) by dependency weight and build time only.

## What this says

- **wasmi runs compiled Bench 1.9x to 14.8x faster than the tree walker, and 6x to 14x slower than V8's compiled engine.** On the three numeric workloads (`fm`, `spot`, `raw`) it is 7.8x to 14.8x faster than `wb --engine tree`; on `peg` (heap, strings, maps, 802 bridged `chars` calls) only 1.9x. Native compiled would therefore close roughly a third to a half of the 30x gap in log terms, not all of it: a JIT (wasmtime) would be needed to get near V8.
- **Its fixed costs are small.** Translating a module is 0.2 ms for a 9.5 KB module and 0.8 ms for the 58.5 KB PEG module (eager); linking and instantiating is 10 us. A whole cold compiled run (lowering, encoding, translation) costs 2.5 ms (`fm`) to 8.6 ms (`peg`) more than a warm one.
- **It was straightforward to host.** The module needs no core wasm: a native `Backend` of about 250 lines over one wasmi `Memory` ran all four workloads on the first attempt with results equal to the tree walker's. The core stays native; only the module runs in wasmi.
- **The dependency is cheap for wasmi and not for wasmtime.** wasmi adds 16 crates and 17 s of clean release build (1.8 MB hello-world binary); wasmtime adds 161 crates, 1 min 53 s wall (4 min CPU), a 11.0 MB binary.

## Setup

- **Host.** `wasmi-host`, a Cargo crate in `/private/tmp/claude-501/s/209399726141/scratchpad/wasmi82/` (own workspace and lock; the repo's `Cargo.toml` and `Cargo.lock` untouched), depending by path on `bench-check`, `bench-lir`, `bench-math`, `bench-rt`, `bench-wasm` and `wb-commands`. It implements `bench_wasm::engine::Backend` over wasmi, puts that in a `Compiler`, and hands it to `wb_commands::run_cli` through a `Host` whose `compiler()` returns it. So it runs the real `wb bench run <file> <fn> <json> --engine wasm`: parse, check, IR, LIR lowering, `bench_wasm::encode_named`, then wasmi. It is a native core with a native backend (what a `wb` that carried wasmi would be), not the core compiled to wasm.
- **Backend design.** One wasmi `Memory` (32 pages at start, grown on demand) is the module's imported `env.memory`; addresses are offsets into it; chunks (`rt_chunk`, state, session regions) are carved from it by a first-fit free list over a bump pointer, zeroed on handout. The function table is a `Vec<Option<Func>>` (`instantiate` returns the first slot of the module's function exports in order; `call_entry`, `call_alloc`, `call_drop` call through it). `env.block` is a const `Global`; `rt_beat` is a no-op; `bench_math.*` and `rt_prim` are wasmi host functions (`rt_prim` builds a `Backend` over the `Caller` and calls `bench_wasm::engine::bridge_call`, so the primitive bridge runs natively, re-entrantly). The wasmi `Config` raises the recursion and value-stack limits (default recursion depth is 1000; Bench frames nest deeper) and uses `CompilationMode::Eager` (translation happens in `Module::new`, so it is timed apart from the run; `WASMI_LAZY=1` selects wasmi's default, lazy).
- **Engines compared**, per workload and unit, large and small size as in the README's method (difference of medians over the difference in units; small sizes cancel parse, check, lowering and, for the cached modules, translation):
  - **tree**: `target/release/wb bench run … --engine tree --steps 1e11 --cells 1e11` spawned per sample (a release `wb` built in this worktree, `cargo build --release -p wb-cli`), 5 samples (3 for `spot`).
  - **wasmi**: `wasmi-host`, in process, the `Compiler`'s module cache warm after the first run (so **translation is not in the per-unit figure**; it is in the cold and instantiate figures below), 11 samples; a first pass of 9 is given in brackets.
  - **node compiled**: the interp-speed wasm runner (`scripts/interp-speed/wasm-runner`, built to a scratch target dir) in node 26 under `--no-liftoff` (V8 steady state, as the README's default), `--engine wasm`, 9 samples, failing if the run fell back to the IR interpreter.
- **Workloads** are `fm.bench` `voice` (0.01 s and 2 s at 44.1 kHz), the optics port plus `optics-driver.bench` `spotWork` (n 3 and 40) and `rawWork` (m 10 and 20,000), and the PEG port plus `peg-driver.bench` `pegWork` (20 and 400 statements): the sizes and arguments of the retired `time.mjs` (recovered with `git show f17fc1ef:scripts/interp-speed/time.mjs`). Units: 87,759 samples; 3,537 aimed rays (3,552 minus 15); 59,970 raw rays (3 x 19,990); 380 statements. Every engine's result is the same: `fm` count 88,200, sum 9.861325860183946; `spot` 3,552 rays, sum -53239.61783505708; `raw` 60,000 rays, 34,250 landed; `peg` 9,801 nodes, 76,988 steps, 2,600 memo hits.

## Results

Per-unit times, microseconds. "x tree" is the tree walker's time over the engine's (how many times faster); "x node" is the engine's time over node compiled's.

| Workload (unit) | tree (wb, spawned) | wasmi, eager, warm | node compiled | wasmi x tree | wasmi x node | tree x node |
|---|---|---|---|---|---|---|
| `fm` (sample) | 4.261 | 0.547 (first pass 0.602) | 0.063 | 7.8x faster | 8.7x slower | 68x |
| `spot` (aimed ray) | 100.09 | 8.053 (8.692) | 1.341 | 12.4x faster | 6.0x slower | 75x |
| `raw` (raw ray) | 19.937 | 1.351 (1.494) | 0.221 | 14.8x faster | 6.1x slower | 90x |
| `peg` (statement) | 384.27 | 200.36 (231.49) | 14.237 | 1.9x faster | 14.1x slower | 27x |

Spreads (IQR over the median of the large size): tree 1 to 4%; wasmi 2 to 5%; node 0 to 7%. The two wasmi passes differ by up to 15% (`peg`) at load 6, so read the ratios to one digit. For reference, the slice 2 measurement has JS warm at 12.4 us per PEG statement, so compiled PEG in V8 is at JS speed and wasmi is about 16x that.

Lazy translation (wasmi's default; `WASMI_LAZY=1`) gave the same per-unit times within noise (`fm` 0.555, `peg` 203 us).

**Fixed costs (wasmi, eager).** From the host's own counters around `Module::new` and the linker (`Stats` below), at load 6:

| Module | Bytes | `Module::new` (validate and translate) | link and instantiate | cold large run minus warm large run |
|---|---|---|---|---|
| `fm` voice | 9,523 | 0.20 to 0.48 ms | 0.01 ms | 2.5 ms |
| optics `spotWork` | 13,367 | 0.26 ms | 0.01 ms | 1.8 ms |
| optics `rawWork` | 8,782 | 0.20 ms | 0.01 ms | 1.8 ms |
| PEG `pegWork` | 58,553 | 0.75 to 0.82 ms | 0.01 ms | 8.6 ms |

The last column is lowering, encoding, translation and instantiation together (cold large 56.4, 34.1, 92.8, 104.6 ms against warm large 53.9, 32.3, 91.0, 96.0 in the first pass). Lazy mode moves `Module::new` to 0.03 to 0.04 ms and the translation into the first call. For scale, instantiating is 3.7 ms of a 8.4 to 9.4 ms cold compile of the data legs' hooks in node ([the slice 2 measurement](2026-12-07-bench-wasm-slice2-measured.md), section 5; a different, larger module, so only the order of magnitude compares). **Per-module instantiate cost is about 0.2 to 0.8 ms, 10 us of it linking.**

## Dependency weight

Hello-world crate per runtime (instantiate a 1-function module, call it; `cargo build --release`, `opt-level 3`, `lto`, one codegen unit, clean target dir, sources already fetched), `cargo tree --prefix none -e normal | sort -u | wc -l` minus the root:

| Runtime | Crates added | Clean release build (wall, CPU) | Hello binary |
|---|---|---|---|
| wasmi 2.0.5, default features | 16 (wasmi, wasmi_core, wasmi_ir, wasmi_collections, wasmparser, bitflags, bumpalo, libm, memchr, spin, and the `wat` feature's wast, wat, wasm-encoder, unicode-width, leb128fmt) | 16.8 s, 25.8 s | 1.77 MB |
| wasmtime 52.0.0-rc.1 (the crates.io latest), default features | 161 (21 of them cranelift) | 1 min 53 s, 238 s user | 10.96 MB |

The wasmi default `wat` feature (a text-format parser the kit does not need) is 5 of its 16 crates and could be turned off. Wasmtime's build ran while the load rose from 6 to 13, so its wall time is inflated; the CPU figure is the better one. Wasmtime was not timed on the workloads: it needs the same `Backend` (its API has the same shape: `Memory`, `Linker`, `TypedFunc`), and the brief asked only for its weight. **For comparison, the whole repo's clean release `wb` build took 68 s** (`cargo build --release -p wb-cli`, first build in this worktree's target dir, 2026-12-09, load about 5; not a controlled clean build): wasmtime would roughly double it; wasmi would add a quarter.

## What blocked or was approximated

- **Not blocked.** The brief anticipated running the core's own wasm under wasmi. That was not needed: `Compiler` takes any `Backend`, so a native one serves, and the core stays native. The one snag was the `Send + Sync` bound (wasmi host functions are `Send + Sync`; the shared allocator state is an `Rc<RefCell<..>>` wrapped in a `SendRc` with an `unsafe impl`, sound only because the store never leaves its thread; a product version would use an `Arc<Mutex<..>>` or keep the state in the store's data).
- **Approximated: allocator.** First-fit over a free list with no coalescing; fine for four workloads, not a design for a long-lived session. The product would reuse the page backend's chunk lists (`crates/wb-wasm/src/compiled.rs`), which already separate run, state and region chunks.
- **Not exercised.** Only `wb bench run --engine wasm` was run. Not tried: resident sessions (`wb bench play`; the regions are implemented but unrun), budget cuts (steps, depth, cells) and traps through wasmi, the depth rule's calibration (`STACK_BYTES`, calibrated on V8's stack; wasmi's own limits were raised so they would not interfere, so the fallback `Why::Threw` path was never taken), wasmi under the Rust test suites. The four workloads agree with the tree walker on every result field, which is the only correctness evidence.
- **The `peg` ratio is not explained.** wasmi is only 1.9x faster than the tree walker there, against 8 to 15x on numeric code. 802 bridged calls per run do not account for it by their count (about 0.25 ms of a 80 ms run at the compiler-toolkit study's 295 ns per call; ours go through a `Caller`-based `Backend` that copies bytes through `Vec`s, so they cost more, but a profile was not taken). The likely share is memory-heavy generated code (loads, stores, calls) where an interpreter's per-instruction dispatch matters most. A profile (`perf`/`samply` on `wasmi-host`) is the next step if `peg`-like workloads decide the question.
- **Sizes.** `spot` at n 40 runs in 30 ms on wasmi and 6 ms on node, so its node and wasmi per-unit figures rest on small differences (4.7 ms in node); the `spot` node ratio is good to perhaps 10%.
- **Machine.** Dev M5 Pro under load, not the M1 Air; ratios between engines may differ there, and none of this was measured on it.

## Reading it

wasmi would make `wb` and the Rust tests run numeric Bench 8x to 15x faster than the tree walker for about 17 s of build and a 1.8 MB, 16-crate dependency, plus roughly 300 lines of native backend (the working one is 250 lines; add sessions, budgets and tests). For a heap-heavy program such as the PEG port the win is about 2x. It would not make native Bench as fast as the page: V8 is 6x to 14x faster than wasmi, and a JIT such as wasmtime (161 crates, about 2 minutes, 11 MB) is what that would take. The decision turns on whether a 2x to 15x native speedup, with the tree walker kept as the fallback and the reference, is worth the dependency; the tree walker would still be needed for the page's parity checks either way.

## Reproduce

Needs the worktree's `wb` and the runner built, the scratch crate below, and `node` 26.

```sh
cargo build --release -p wb-cli                                   # target/release/wb (68 s, clean)
cargo build --release --target wasm32-unknown-unknown \
  --manifest-path scripts/interp-speed/wasm-runner/Cargo.toml --target-dir <scratch>/runner-target
  # note: this rewrites scripts/interp-speed/wasm-runner/Cargo.lock; git checkout it afterwards
node gen-args.mjs                    # args/<w>-{small,large}.json and args/<w>.bench (see Setup for the inputs)
cd wasmi-host && cargo build --release
uptime
node measure.mjs tree <fm|spot|raw|peg> 5                         # wb --engine tree, spawned
node --no-liftoff measure.mjs node <fm|spot|raw|peg> 9            # the runner in node, compiled engine
./target/release/wasmi-host bench args/fm.bench voice args/fm-small.json args/fm-large.json 87759 11 wasmi
#   ... spot.bench spotWork 3537 | raw.bench rawWork 59970 | peg.bench pegWork 380 ; add --fresh for a new compiler per sample, WASMI_LAZY=1 for lazy translation
# dependency weights: a crate with `wasmi = "2.0.5"` (or `wasmtime = "=52.0.0-rc.1"`) and a 1-function module
cargo build --release ; cargo tree --prefix none -e normal | sort -u | wc -l
```

`measure.mjs` (60 lines) spawns `wb bench run <args/w.bench> <fn> <args json> --engine tree --steps 100000000000 --cells 100000000000` for the tree rows, and for the node rows loads the runner wasm with `coreImports` from `web/compiled.js`, writes the NUL-separated argument list and file into its memory, calls `run`, and throws if `note_len()` is nonzero (the run fell back). Both take the median of `samples` runs at each size and print `(large - small) / units`.

### The scratch crate's essential code

`Cargo.toml` dependencies: `wasmi = "2.0.5"`, and path dependencies on the worktree's `bench-check`, `bench-lir`, `bench-math`, `bench-rt`, `bench-wasm`, `wb-commands`; its own `[workspace]`; `[profile.release] opt-level = 3, lto = true, codegen-units = 1`.

`main.rs`, the host and the call (the rest is median and printing):

```rust
struct One { text: String, comp: RefCell<Compiler>, mem: bench_check::MemorySources }
// impl SourceProvider for One: every method forwards to `self.mem` (an empty MemorySources)
impl Host for One {
    fn read_entry(&self, _: &str) -> Result<String, String> { Ok(self.text.clone()) }
    fn read_bytes(&self, p: &str) -> Result<Vec<u8>, String> { Err(format!("{p}: none")) }
    fn write_file(&self, p: &str, _: &[u8]) -> Result<(), String> { Err(format!("{p}: none")) }
    fn compiler(&self) -> Option<&RefCell<Compiler>> { Some(&self.comp) }
}
// one timed run:
let argv = ["bench", "run", file, func, args_json, "--engine", "wasm", "--steps", "100000000000", "--cells", "100000000000"];
let t = Instant::now();
let out = wb_commands::run_cli(&argv_strings, &host);   // out.exit == Exit::Ok, out.stdout is the JSON result
```

`backend.rs`, the parts that decide anything (the memory ops, `store`, `read_bytes`, `write_bytes`, `with_bytes`, `region_*` and `state_*` are a few lines each over `memory.data(ctx)` / `data_mut`):

```rust
pub struct Be<C: AsContextMut<Data = ()>> { ctx: C, sh: Rc<RefCell<Shared>>, engine: Option<Engine> }
struct Shared { memory: Memory, table: Vec<Option<Func>>, chunks: Vec<Chunk>, free: Vec<(u32, u32)>, bump: u32, owner: u32, regions: u32 }

impl Be<Store<()>> {
    pub fn compiler() -> Compiler {
        let mut cfg = Config::default();
        cfg.compilation_mode(CompilationMode::Eager);
        cfg.set_max_recursion_depth(1_000_000);
        let _ = cfg.set_max_stack_height(256 << 20);
        let engine = Engine::new(&cfg);
        let mut store = Store::new(&engine, ());
        let memory = Memory::new(&mut store, MemoryType::new(32, None)).unwrap();
        let sh = Shared { memory, table: vec![], chunks: vec![], free: vec![], bump: 4096, owner: 0, regions: 0 };
        Compiler::new(Box::new(Be { ctx: store, sh: Rc::new(RefCell::new(sh)), engine: Some(engine) }))
    }
}

impl<C: AsContextMut<Data = ()>> Backend for Be<C> {
    fn instantiate(&mut self, bytes: &[u8], block: u32) -> Result<u32, i32> {
        let engine = self.engine.clone().ok_or(-1)?;
        let module = Module::new(&engine, bytes).map_err(|_| -1)?;           // timed into Stats.parse
        let mut linker: Linker<()> = Linker::new(&engine);
        linker.define("env", "memory", self.sh.borrow().memory).unwrap();
        linker.define("env", "block", Global::new(&mut self.ctx, Val::I32(block as i32), Mutability::Const)).unwrap();
        let sh = SendRc(self.sh.clone());   // Rc wrapped in `unsafe impl Send + Sync`: wasmi host funcs must be both
        linker.func_wrap("env", "rt_chunk", move |mut c: Caller<'_, ()>, min: u32| -> u32 {
            let mut be = Be { ctx: &mut c, sh: sh.get(), engine: None };
            let owner = be.sh.borrow().owner;
            be.alloc(if owner == 0 { 0 } else { 2 }, min.max(bench_lir::region::MIN_CHUNK), owner).unwrap_or(0)
        }).unwrap();
        linker.func_wrap("env", "rt_beat", || {}).unwrap();
        // rt_prim: the same, `bench_wasm::engine::bridge_call(&mut be, prim, site, args, result)` over a Be<&mut Caller>
        // bench_math.{exp,log,sin,cos,tan,sign,roundHalfUp,roundHalfAway,roundHalfEven,atan2,pow,hypot,fmod,hypot3}:
        //   linker.func_wrap("bench_math", name, |x: f64| bench_math::sin(x)) etc., as wb-wasm's compiled.rs exports them
        let inst = linker.instantiate_and_start(&mut self.ctx, &module).map_err(|_| -2)?;   // timed into Stats.inst
        let mut sh = self.sh.borrow_mut();
        let first = sh.table.len() as u32;
        for e in module.exports().filter(|e| e.ty().func().is_some()) {      // export order = slot order
            sh.table.push(inst.get_export(&self.ctx, e.name()).and_then(|x| x.into_func()));
        }
        Ok(first)
    }
    fn call_entry(&mut self, slot: u32, args: u32, result: u32) -> Option<i32> {
        let f = self.sh.borrow().table[slot as usize]?;
        f.typed::<(i32, i32), i32>(&self.ctx).ok()?.call(&mut self.ctx, (args as i32, result as i32)).ok()   // Err = a trap: None, as a thrown call
    }
    // call_alloc / call_drop: the same through typed::<i32, i32> and typed::<(i32, i32), ()>
    // load: `mem.decode(&memory.data(&ctx)[addr..addr + mem.bytes()])`; store: `mem.encode(bits, &mut ...)`
    // run_chunk/state_alloc: `alloc(list, len, owner)`: first-fit in `free`, else bump (growing the memory by pages), zeroed
    // run_free / state_free / region_free: move the matching chunks' ranges back to `free`
}
```

## Decisions

- **A native `Backend`, not the core in wasm under wasmi.** *Passed over:* running `wb-wasm`/the interp-speed runner under wasmi, which is what the brief suggested as a fallback. It would have measured the core's own code (parse, check, bridge, allocator) at wasmi speed, which a native host would not do, and needed a hand-written table and import bridge; the backend trait made the honest setup the smaller one. Pick the other reading if the question becomes "ship one wasm core everywhere".
- **Eager translation timed apart.** *Passed over:* wasmi's lazy default for the headline; the per-unit figures are the same, and eager makes the translate cost a number instead of a smear over the first call.
