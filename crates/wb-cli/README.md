# wb-cli: the `wb` binary

A thin shell: it reads the command line, answers `wb-commands`' file questions from the disk (the only file I/O in the workspace's commands, implementing `bench_check::SourceProvider` there), prints what the verb returns and exits with its code. Every decision lives in [wb-commands](../wb-commands/README.md). Native only (it is not built for wasm).

```
cargo run -p wb-cli -- bench check scripts/bench-lang-trial/legs/round7/optics-sonnet/optics.bench
cargo run -p wb-cli -- bench run scripts/bench-lang-trial/legs/round7/optics-sonnet/optics.bench sag '[50.0, 10.0]'
```

`wb bundle` writes a file, so `DiskHost` also implements `read_bytes` and `write_file`: the only places the workspace's commands touch the disk beyond reading.

## Tests

`cargo test -p wb-cli`: `tests/format.rs` runs `wb bench format` on temp files (in place through a temp file and rename, `--check`, CRLF to LF, a parse error leaves the file as it was and exits 4); `tests/cli.rs` runs the binary (`CARGO_BIN_EXE_wb`) and asserts stdout, stderr and exit codes: the primers, usage errors with their remedies, `check` on the five corpus files that check clean and on `peg.bench` (refused with `A007`/`A037`, as bench-check's README says), `--json`, a missing file, imports on disk; `run` with f64 results compared bit for bit with Rust's own arithmetic, a record result, a failure, a trap with its place, the step and depth budgets, and every usage error.

`DiskHost` also serves data files: a `file` declaration's path is read from disk relative to the declaring file (as a `use` path is), and a glob lists its folder, so `wb bench check` refuses a data-name typo and a JSON file that does not decode (`tests/data.rs`). A file or folder that cannot be read counts as not held, so its names are taken unchecked. Each data file is read once and leaked (one command per process).

## Traps

- **A corpus test fails after a file under `scripts/bench-lang-trial/legs` moves** → the tests read those paths from the repository; update `legs()` and the names in `tests/cli.rs`. (confirmed 2026-12-04)
