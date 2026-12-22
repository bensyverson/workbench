# rust-tests

The pre-commit hook's Rust test run. `cargo test` runs the workspace's test binaries one after another (about 33 s, 2026-12-09, M5 Pro); this builds the same binaries and runs them all at once, each in its package's folder, then runs the tests named `timed_*` one binary at a time (about 26 s, 2026-12-10, with other work on the machine; the same tests, the same counts).

```
node scripts/rust-tests/rust-tests.js                       # the hook's run: prints one summary line, or each failing binary's output
node scripts/rust-tests/rust-tests.js --jobs 4 --top 10     # at most 4 binaries at once; name the 10 slowest
node scripts/rust-tests/rust-tests.js -- --ignored          # every binary at once with these args, in one phase
node scripts/rust-tests/rust-tests.js --prerelease          # only the tests ignored as "prerelease" (+ "release" under WB_SWEEP=full), same two phases, the binaries in `LONG` first
```

`--prerelease` is the Rust part of [`npm run test:prerelease`](../prerelease/README.md). `ignored.js` reads each `#[ignore = "<reason>"]` from `crates/**/*.rs` and skips every test whose reason is not `prerelease`, so a red probe ignored for a filed finding does not fail the run (the Rust half went from 723 s to the figure in [the findings](../../project/2026-12-10-prerelease-suite-times.md)).

Exit 0 when every binary passes, 1 when one fails, 2 on a bad flag, 4 when the test build fails.

**A test that asserts on wall time is named `timed_<name>`.** In the first phase every other binary is running, and the load changes as binaries start and end, so a timing (even a ratio of two timings) is skewed. The `timed_` phase runs while nothing else does. A test that only prints a time needs no prefix.

The run is bound by CPU: about 480 s of test CPU (user plus sys) on an M5 Pro (18 cores), measured 2026-12-15 with `/usr/bin/time -p <binary> -q --skip timed_`, one binary at a time, warm C cache: wb-core's integration tests 122 s, bench-export's 106, wb-cli's 101, bench-c's 39, bench-lir's 37, then bench-ir 20 and wb-run 19. The gate ran in 36.2, 37.2 and 37.3 s wall (`time node scripts/rust-tests/rust-tests.js`, load average 3, 26 and 40: other agents' builds and tests were running, so the machine was never idle for long); at 18 cores the CPU alone is about 27 s, so the 30 s budget needs about 100 s less test CPU, which no one test gives (the longest wb-core test is 2.3 s of 1400; a `sample` of wb-core's binary puts most of its CPU in bench-eval's interpreter). On 8 cores it cannot drop below about 40 s, so cutting test CPU still counts. A corpus program that is slow in one harness is slow in every one that runs it: one took 12 s in a single bench-lir test before `RT_CELLS` (`crates/bench-ir/tests/run_common/mod.rs`).

**The C the tests compile is cached.** `crates/bench-c/tests/cc_cache` (used by bench-c's and bench-export's tests) keeps each warning-free build in `target/tmp/cc-cache` under a hash of the compiler's version and every input, so a run compiles only what changed; `WB_CC_CACHE=off` turns it off, and entries over 14 days old are removed. The same code removes test scratch folders in `target/tmp` named `<tag>-<pid>[-<n>]` and idle over 30 minutes (at most 5 s a process); a session's runs had left 4.8 GB there (64 GB and 73,000 folders in the main checkout, measured with `du -sh target/tmp`, 2026-12-15). In the gate a sanitized build compiles at `-O0` without `-g` (clang takes about ten times longer over a large generated unit at `-O1` under the sanitizers); `WB_SWEEP=full` compiles as written. On 2026-12-14, warm, the cache cut bench-export's test binary from 784 to about 150 CPU s; a cold run (a new worktree, or a change to the emitted C) still compiles everything.

## Traps

- **The prerelease Rust leg dies in under a second with "N ignore attributes but M tests found"** → the reader counts every `#[ignore` in a file, a doc comment that quotes the attribute included; reword the comment. (confirmed 2026-12-12)
- **A `*_not_quadratic` or other timing test fails in the hook but passes alone** → it asserts on wall time without the `timed_` prefix, so it ran beside other binaries. Rename it `timed_<name>`. (confirmed 2026-12-09)
- **A test binary placed from the cc cache is SIGKILLed now and then** → the cache must copy it into place, never hard-link it (2 of 10 runs failed with links, 0 of 15 with copies). (confirmed 2026-12-14)
