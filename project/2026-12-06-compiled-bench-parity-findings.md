# Compiled Bench against JavaScript: the workloads timed, in node and in the page

Leaves `p0cCHa` (the 3x bar) and `cmOko3` (the page core hosts the compiler), session 55, agent wasm55. Goal: the optics and FM workloads run compiled within 3x of warm JavaScript ([the design's bar for slice 1](2026-12-05-bench-wasm-design.md); the interpreters measured 64 to 190x in [the speed spike](2026-12-05-interpreter-speed-spike.md)).

## Result: all three workloads are at or under 2x

Tool: `node scripts/interp-speed/time.mjs --strip --samples 5` (Node 26 / V8, the wasm runner built as in `scripts/interp-speed/README.md`; native `wb` from `cargo build --release -p wb-cli`). Machine load, `uptime` before and after the run: 2.79 and 3.00 (1-minute averages, 18 cores). Compare ratios within the run only. Per unit; `fixed` is the small run's whole time (parse, check, lower, encode, instantiate, run of a few units).

| Workload (unit) | JS warm | tree | ir | wasm tree | wasm ir | **wasm compiled** | no checks | no charges | neither |
|---|---|---|---|---|---|---|---|---|---|
| fm (sample) | 45.7 ns | 70.2x | 121.8x | 113.3x | 162.4x | **1.85x** (84.6 ns) | 1.84x | 1.89x | 1.92x |
| spot (aimed ray) | 1.13 us | 70.1x | 118.8x | 122.3x | 158.0x | **1.22x** (1.38 us) | 1.18x | 1.22x | 1.18x |
| raw (raw ray) | 191.0 ns | 78.4x | 131.7x | 134.5x | 170.7x | **1.17x** (222.7 ns) | 1.17x | 1.14x | 1.15x |

Criterion VtW: passes. Every row prints the same results: spot `-53239.61783505708`, 3,552 landed; raw `-513470.63061259035`, 34,250 of 60,000; fm sum `9.861325860183946`, 88,200 samples, identical in tree, ir, wasm tree, wasm ir and compiled (the JS twin's fm sum is `9.86132586018396`: its arithmetic differs in the last digits, as before). The compiled row throws if the program fell back to the IR interpreter, so the figure is compiled code.

The costs the design asked about (foundations section 10, question 3), same run, same process: **checked arithmetic and step charges cost nothing measurable on these workloads**. Dropping the checks moves fm by -0.5%, spot -3%, raw 0%; dropping the charges +2%, 0%, -3%; dropping both +4%, -3%, -2%. The spread of each row is 1 to 4%, so every difference is inside the noise. V8's optimizing tier evidently hoists or folds the run-block loads and the overflow tests. Criterion DXY: passes. The design's options for each cost (cheaper charges, a status test after calls, an inline sin) are not needed for slice 1: do not build them for speed. The switch is `bench_wasm::Strip` (`encode_with`, `Compiler::set_strip`; test-only, a stripped module does not trap); a unit test (`crates/bench-wasm/tests/strip.rs`) shows each flag removes exactly its statements.

Reproduce: `cargo build --release -p wb-cli`, then the runner build in `scripts/interp-speed/README.md`, then the command above (add `--skip-interp --only <name>` to time only JS and compiled).

## In the page

The bundled single-file page (`wb bundle <file> --wasm target/wasm32-unknown-unknown/release/wb_wasm.wasm --out page.html`, 4.7 MB with the core inline) of one FM voice (`fm.bench` plus `fn demo() -> Out { return voice(220.0, 2.0, 44100.0) }`).

- **Found and fixed: the bundled page never started.** `web/host.js` imports `compiled.js` (leaf c6jNlE), but `crates/wb-bundle`'s module list did not include it, so a bundled page said "The page could not start: Can't find variable: coreImports". A test now requires every imported module to be bundled before its importer (`every_module_a_module_imports_is_bundled_before_it`; red first). The page's own node tests never saw it because they import the modules, not the bundle.
- **WebKit (headless, `sleepy`), from `file://`: passes.** The page settles and shows `{"count":88200,"peak":0.9993501687868661,"sum":9.861325860183946}`, the tree walker's result. It ran compiled: the host's trace puts the settle's `tick` (check, lower, encode, instantiate, run of 88,200 samples) at 40 ms, where the interpreter needs about 0.3 to 0.5 s for 88,200 samples. With a 44-sample run the `tick` takes 24 to 25 ms (three loads), so about 25 ms of a first run is check, lowering, encoding and instantiation in WebKit (timer resolution about 1 ms), against about 1 ms for the whole small run in node. That gap is the one thing worth profiling before slice 2 (it is paid once per program, since the module is cached; a first run after each edit pays it, because the cache key is the program).
- **Chromium: not checked.** No Chromium or Chrome is installed here, and no playwright; the pen.dev browser tool needs a `.pen` document. Chromium's engine is V8, which is what the node rows above measure, and the 2026-12-05 spike already showed generated wasm compiling from `file://` in Chromium 152.
- **Safari (the app): not checked.** `sleepy` is the same engine headless, not Safari.app; driving Safari would need Apple Events permission prompts.
- **Published artifact: the main thread publishes, Ben opens.** The bundled page is built the way above. To build the page Ben should open: `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`, `cargo build --release -p wb-cli`, then the `wb bundle` command with the document of choice (it needs a function with no parameters, since the picker lists those) and publish the one HTML file as an artifact. Open it signed in: the Result panel should show the same JSON as `wb bench run <file> <function> --engine tree`; generated wasm compiling inside an artifact was already confirmed by Ben on 2026-12-05. Criterion Y3e stays open for the artifact part only.

## The page core hosts a compiler (cmOko3, F3)

`Session::with_compiler` (wb-core) holds a `Compiler`; the page's `OpenDoc` host returns it from `Host::compiler()`, and `run_function` passes `--engine wasm` when it has one. wb-wasm gives the session a `WasmBackend` compiler on wasm builds, so the page's settled run is compiled code (a program the compiler refuses runs on the IR interpreter). Native builds have no compiler and keep the tree walker. Consequence: every host of `wb_wasm.wasm` must now supply the three `env` imports; `web/test/wasm.mjs` `instantiateCore` does for the node tests. Test: a boundary test counts the page's `instantiate` and `call` imports through a real settle (1 and 1); a Rust test shows the run reaches the compiler and answers the same. The core's gzipped size went 1,126,041 to 1,137,224 bytes (+11,183, +1.0%); `crates/wb-wasm/SIZE` is the new value.

Also: F4 (`newestSource` now sees the root `Cargo.toml` and `rust-toolchain.toml` and skips only a crate's own `tests/`), a refused program is remembered (a rerun does not lower and encode again), and `run_module` no longer reads in-out values it discarded (it still finds the blocks they own, to drop them).

## What slice 2 should change

- Nothing for speed on these workloads. Slice 2's forms (heap-heavy code, strings, lists in hot loops) have not been timed here: time one before deciding the allocator's costs.
- Profile the ~25 ms first-run cost in the page (check, lowering, encode, instantiate) in WebKit and Chromium; the speed bar is met, the first-edit latency is the thing a user feels.
- Decide whether the page keeps `--engine wasm` as the only path or offers the IR interpreter as a user choice; today the interpreter is the automatic fallback only.

## Not done

Chromium and Safari.app page checks; the published artifact check (Ben).
