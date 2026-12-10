# suite-times

Where the JS fast suite's time goes. Runs `npm test`'s file set (its patterns, read from package.json) with node's junit reporter and prints the total (tests, files, sum of test times) and the slowest test files (the sum of their tests' own times) and the slowest single tests.

```
node scripts/suite-times/suite-times.js [--top 25]
node scripts/suite-times/suite-times.js --xml <junit.xml> --top 40   # read a report already written
node scripts/suite-times/suite-times.js --prerelease                  # the JS prerelease files instead of the fast suite
```

The Rust prerelease tests' times: `RUSTC_BOOTSTRAP=1 cargo test --workspace --no-fail-fast -- --ignored --skip red_probe_ -Z unstable-options --report-time` (every ignored test, one binary after another, the red probes and measuring tools that the prerelease run skips included; two of them fail by design), or `WB_SWEEP=full node scripts/rust-tests/rust-tests.js --prerelease` for the release tier's wall time.

Tests run in parallel across files, so the suite's wall time is bounded by the sum of all test times divided by the cores, and by the longest file. Cut the sum first (move long seeded runs, sweeps and trial-harness checks to `prerelease/`), then the longest files.

## Traps

- **`npm test` fails the wasm-driven tests ("is missing" or "is older than the Rust sources") in a fresh worktree or after a Rust source edit** → build the three wasm files and touch them: `cargo build -p wb-wasm --target wasm32-unknown-unknown --profile wasm-dev`, the same for `-p bench-wasm-check` and for `-p wb-run --example wasm_replay`, then `touch target/wasm32-unknown-unknown/wasm-dev/*.wasm target/wasm32-unknown-unknown/wasm-dev/examples/wasm_replay.wasm`. (confirmed 2026-12-09)
- **Times read high and the suite goes over 30 s while other agents build Rust** → compare the sum of test times or `/usr/bin/time -p npm test` user+sys, not wall time, and note the load (`uptime`). (confirmed 2026-12-05)
- **A file named `test-*.js` anywhere is run by `npm test` as a test** → don't name a tool script `test-<x>.js`. (confirmed 2026-12-05)
