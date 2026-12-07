# project/

Dated plans, findings, designs and decisions, the written history of the workbench kit. A dated document is a point-in-time record: it is corrected in place, as a marked block quote, never silently edited. The binding rulings are in [delivery decisions](2026-11-23-delivery-decisions.md); live plans are in `job`. `agents/` holds the shared rules for agents (generated; do not edit them), and `backlog.md` holds work decided against.

## Worktrees and integration

An agent works in its own git worktree under `.claude/worktrees/<name>`. A worktree has no gitignored files, so it has no `node_modules`: link the main checkout's with `ln -sfn /Users/ben/git/workbench/node_modules <worktree>/node_modules` and remove the link before handing back. `npm test` needs no packages and runs without it. `.gitignore` names `node_modules` without a trailing slash so that the link, a file, is ignored too.

Rust: each worktree builds into its own `target/` (gitignored, so a fresh worktree starts cold; see the build times in the notes of leaf `aiHaM4`). Do not share one `CARGO_TARGET_DIR` between worktrees: cargo locks the directory for a whole build, so parallel agents would queue on each other. Stale worktrees each keep a `target/`; delete them at integration. When more than three agents may build at once, the dispatcher sets `CARGO_BUILD_JOBS` (cores divided by the number of building agents, at least 2) so they do not starve each other. `rust-toolchain.toml` makes the first `cargo` call in a worktree install the pinned toolchain if the machine lacks it, which needs the network.

`.jobs/log/*.jsonl` is tracked, and it is `job`'s source of truth: every `job` write appends to it, uncommitted. `.jobs.db` is a disposable cache that the next write rebuilds from the log.

## Traps

- **`npm test` shows 50 to 106 failures ("older than the Rust sources", or a missing wasm) in a fresh worktree or after any Rust edit** → build and touch all three wasm-dev artifacts: `cargo build -p wb-wasm -p bench-wasm-check --target wasm32-unknown-unknown --profile wasm-dev`, `cargo build -p wb-run --example wasm_replay --target wasm32-unknown-unknown --profile wasm-dev`, then `touch` `wb_wasm.wasm`, `bench_wasm_check.wasm` and `examples/wasm_replay.wasm` under `target/wasm32-unknown-unknown/wasm-dev/` (the hook does this; a subagent's gate must too). (confirmed 2026-12-07)
- **Job notes, claims and closes vanish after a `git reset --hard` or `git checkout .`** → `.jobs/log/*.jsonl` is the record and `.jobs.db` only a cache rebuilt from it: commit `.jobs` (a squash commit doesn't stage it) before any reset. (confirmed 2026-12-05)
- **A worktree's `npm run typecheck` fails: no `node_modules`** → link it with `ln -sfn` (not `ln -s`: a second plain `ln -s` follows the first link and writes a self-link into the main checkout's real folder). (confirmed 2026-11-27)
- **A `*.test.js` probe kept under `local/` fails `npm test` and the commit** → `local/` is gitignored but still globbed: name kept probes `*.probe.js`, and extract an old `kit/` for comparison under the job's scratch directory. (confirmed 2026-11-29)
- **Two parallel branches, each green, break each other once one tightens a contract** → before squashing a branch that refuses something new, grep the other branches' tests and fixtures for the pattern and run the suite on the combined tree. (confirmed 2026-11-26)
- **`git reset --hard` on main loses the session's uncommitted job claims, notes and `done`** → drop a staged squash with `git restore --staged --worktree -- <its paths>`, or commit `.jobs/log` first. (confirmed 2026-11-26)
- **A worktree agent's first `job claim` without `--db` writes to the worktree's tracked `.jobs/log`** → pass the main checkout's `--db` on every call; at integration check `git -C <worktree> status --porcelain .jobs` and delete any stray log file before the snapshot. (confirmed 2026-11-27)
- **A harness-made worktree is deleted on hand-back when only gitignored files changed, so probes kept under `local/` vanish** → save kept probes to the session scratchpad (an absolute path in the brief), or return their text in the report. (confirmed 2026-11-29)
- **`git merge --squash` of an agent's snapshot refuses while `.jobs/log` is modified on main** → commit the log before each squash, and delete no branch until the merge has succeeded. (confirmed 2026-11-30)
- **Every `.js` under any folder named `test/` runs as a test, not only `*.test.js`** → keep fixtures, helpers and candidate code beside `test/`, never in it. (confirmed 2026-11-24)
- **An agent dispatched while the shell sits in a worktree branches from that worktree's HEAD** → return the main thread's shell to the main checkout (or use `git -C`) before dispatching. (confirmed 2026-12-03)
- **`npm run test:prerelease` fails on a review's red probe, and cargo stops before the other crates** → name a red probe for a filed leaf `red_probe_<what>` with `#[ignore = "red probe for <leaf>"]`; the prerelease run skips that prefix; brief every reviewer with it. (confirmed 2026-12-07)
