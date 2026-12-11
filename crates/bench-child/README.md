# bench-child: the C engine, as a child process

`--engine c` on `wb run`, `wb play`, `wb bench run` and `wb bench play`: [bench-c](../bench-c/README.md)'s unit for a Program's hooks, built by the host's C compiler into a cached binary and run behind a pipe. A crash or a hang cannot take `wb` down, and there is no `unsafe` ([the stage 3 plan](../../project/2026-12-09-stage-3-c-engine-plan.md)). It implements `bench_lir::session::Backend`, which `wb-run` takes in `RunOptions::c`; the host (`wb-cli`) is the only place that depends on this crate outside tests, so nothing built for wasm runs processes.

```rust,ignore
let engine = CEngine::discover()?;   // WB_CC, or cc, clang, gcc; the error says how to get one
let run = Run::start(&checked, "b", RunOptions { engine: EngineKind::C, c: Some(&engine), ..Default::default() })?;
```

## How it works

- **The compiler** is `WB_CC` (a command, split at spaces: `clang -arch x86_64`) or the first of `cc`, `clang`, `gcc` that passes a check: C11, `-ffp-contract=off` accepted, and a program whose float sum (0, not what a fused multiply-add gives) and 64-bit product are known. A run of the compiler is killed after 5 minutes.
- **The binary** is keyed by a hash of the compiler command, the whole command's `--version` (so a change behind `xcrun` or `ccache` counts), the flags (`-std=c11 -O1 -ffp-contract=off`) and the whole C text, so a param change reuses it and a change of the Program's code does not. It is cached in `WB_C_CACHE`, else `$XDG_CACHE_HOME/wb/c`, else `~/.cache/wb/c`. A binary that does not start (a damaged file) is deleted and built again once. A cache that cannot be written is reported as such, not as a missing compiler. Nothing prunes the cache.
- **The child** (`c/child.c`) holds the linear memory and answers: read, write, allocate, chunk, drop, call, and the blob store's two platform functions as callbacks to the parent. It runs the Program on a thread with a 512 MiB stack (reserved, not committed), enough for the interpreter's frame ceiling, and refuses by name if it cannot make one.
- **The session is bench-lir's `Resident`**, over the child's memory (`ChildMem` is its `ResidentHost`). So the homes, the param table, the trap records and the state hash are the LIR interpreter's own code, and the state stays in the child: it is read out only for a hash or a value. Writes have no reply and ride with the next request; reads are kept in 4 KiB pages until a call, an allocation or a drop.
- **Failures.** A child that dies stops the step with N004 and its signal; one that does not answer within the limit (`WB_C_TIMEOUT` seconds, default 60, 0 for none) is killed by its watchdog and reported the same way; a trap is a trap, with the interpreter's kind and site. A discarded session starts a new child. A child gone between two requests is made again by the next read of the state (`wb-run`'s `ResidentHooks`: the last state read, then the steps since), so a read never comes back empty; a step that finds it gone reports it. Dropping a session kills its child, and a child whose parent is gone (a signal) exits within 50 ms. A Program whose C does not build runs on the IR interpreter, and every command says so with the reason.

## Speed

The pipe is the cost: a step is about 30 round trips (the parent does the session's work through them), so a step that computes little is slower than `--engine wasm`. FM `epiano`, `wb bench play examples/fm-synth/fm-synth.bench --program epiano --until 20 --last --engine <e> --hash-every end` (release, M5 Pro under load, 2026-12-10, 3,446 steps, silent voices): c 1.1 to 1.5 s, wasm 0.63 s, lir 3.5 s. Batching the session's work into the child is the next step if a sweep needs it.

## Tests

`wb-run/tests/it/engines.rs` and the other suites that compare engines hold C to the tree walker; `wb-run/tests/it/c_child.rs` holds the crash, hang and blob cases; `wb-cli/tests/it/c_engine.rs` holds the commands. All need a C compiler. `WB_CC='clang -arch x86_64'` runs them on x86-64 (needs Rosetta), `WB_CC=gcc-14` on gcc.

## Traps

- **`Bad CPU type in executable` with `WB_CC='clang -arch x86_64'`** → Rosetta is not installed (`softwareupdate --install-rosetta`). (confirmed 2026-12-10)
