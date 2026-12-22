# prerelease

The slow suites, run at once. Two tiers:

```
npm run test:prerelease    # a session's wrap-up: every sweep is its extremes plus a seeded sample of the middle
npm run test:release       # a release: every sweep in full (WB_SWEEP=full), the tests ignored as "release" too
node scripts/prerelease/prerelease.js [--release] [--only js|rust|doc]
```

It runs three parts at the same time and prints one line each, with each failing part's output first. Exit 0 when all pass, 1 when one fails, 2 on a bad flag.

| Part | Runs |
|---|---|
| `js` | `**/prerelease/*.prerelease.js` (`node --test`): the browser-driven probes (slow-probe, gpu-parity, the guide trial's check, `host-conformance` in WebKit and Chrome) and the wasm review files |
| `rust` | `node scripts/rust-tests/rust-tests.js --prerelease --jobs 6`: six test binaries at once, the long ones first, only the tests ignored as `"prerelease"` (as `"release"` too under `--release`); `timed_*` tests alone afterward |
| `doc` | `cargo test --workspace --doc` |

Every part runs at niceness 10 (`LOW_PRIORITY`), so other work on the machine goes first.

**Where the time goes, and what keeps it down.** The oracle (the tree interpreter) costs far more than any C it checks. A test that compares several builds with it makes each pass once: `oracle_memo` in `crates/bench-export/tests/it/` shares the passes and the exports between tests that run at the same time, and `split` spreads a long loop of logs over threads. Use them for a new sweep. A readback is compared by `wb gpu --readback`, which computes the reference, so a driver asks for the shader with `--no-reference` (`programOf` in `scripts/gpu-parity/lib.js`). A debug `wb` runs compiled code at release speed only with wasmi's debug assertions off (the root `Cargo.toml`).

**What one test leaves out.** Two `reaction-mac` legs in `macos.prerelease.js` that must fail (a `main.c` that draws nothing, one that takes no pointer) skip, in the prerelease tier only, the tree replay of their 300-frame record (`WB_CHECK_SKIP_TREE_REPLAY=1`, and `check.txt` says `SKIP`); both still replay on c, and the reference leg replays on tree and c. The release tier (`WB_SWEEP=full`) replays all three on the tree, and a trial leg never sets the variable.

## Which `#[ignore]` runs

Cargo cannot filter ignored tests by reason, so `scripts/rust-tests/ignored.js` reads each `#[ignore = "<reason>"]` from the sources and passes every test whose reason is not `prerelease` (or `release`) to `--skip`. A red probe landed for a filed finding (`#[ignore = "to file: ..."]`), a measuring tool or a timing probe is never run, with no naming convention to remember: give the ignore a reason that says what it is. `--skip` matches substrings, so the script fails when a skipped name sits inside a prerelease test's name; rename one. A test a macro names (`fn $name`) is not seen, so it is always run. The script also fails on an `#[ignore` it cannot place (any other shape than attributes and comments between it and the `fn`), and `--prerelease` fails when fewer tests passed than the sources ignore as `"prerelease"`, so a dropped test is loud. `WB_SWEEP` other than `full` or `sampled`, and an unreadable `WB_SEED`, panic rather than run something else.

## A sweep: extremes plus a sample

A test that sweeps a domain draws its cases from `wb_sweep::Sweep` ([crate README](../../crates/wb-sweep/README.md)): both ends and every known-hard value, plus a random sample of the middle from a seed that is new each run. A failure prints `replay with WB_SEED=<n>`; run the test with that variable set (and `-- --ignored <name>`) to repeat it. `WB_SWEEP=full` (what `test:release` sets) makes the same test run every case. Keep the fast suite's own samples fixed: they gate every commit and must not flake.

## Traps

- **A sampled prerelease run is green and the release run is red** → a failure in the middle that the sample missed; run the test with `WB_SWEEP=full`, fix it, and add the case to the sweep's extremes. (confirmed 2026-12-10)
- **`test:prerelease` takes minutes longer in a fresh worktree** → the JS probes build `wb` and the core in release (`cargo build --release`), cold once. (confirmed 2026-12-10)
- **The js part fails "wasm older than the Rust sources" (or a missing wasm)** → the `wasm-dev` artifacts are stale after any Rust edit: build and touch the three, as the Traps of [project/README.md](../../project/README.md) say; the runner does not check freshness. (confirmed 2026-12-12)
- **A part or test binary hangs the run** → each part is killed at `WB_PRERELEASE_TIMEOUT_SECS` (default 1500) and each Rust test binary at `WB_RUST_TEST_TIMEOUT_SECS` (default 600, `rust-tests` process group), reported as `timed out: <name>`; bench-c's compiled programs get 20 s (`WB_C_RUN_LIMIT_SECS`). (confirmed 2026-12-12)
