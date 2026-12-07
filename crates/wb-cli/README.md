# wb-cli: the `wb` binary

A thin shell: it reads the command line, answers `wb-commands`' file questions from the disk (the only file I/O in the workspace's commands, implementing `bench_check::SourceProvider` there), prints what the verb returns and exits with its code. Every decision lives in [wb-commands](../wb-commands/README.md). Native only (it is not built for wasm).

```
cargo run -p wb-cli -- bench check scripts/bench-lang-trial/legs/round7/optics-sonnet/optics.bench
cargo run -p wb-cli -- bench run scripts/bench-lang-trial/legs/round7/optics-sonnet/optics.bench sag '[50.0, 10.0]'
```

`wb bundle` writes a file, so `DiskHost` also implements `read_bytes` and `write_file`: the only places the workspace's commands touch the disk beyond reading.

## Tests

Integration tests are one binary, `tests/it/main.rs` (`cargo test -p wb-cli --test it [<file name>]`; the file name filters by module). **To add a test file:** put it in `tests/it/`, add `mod <name>;` to `tests/it/main.rs`, and reach a helper folder (`tests/common/`, declared there with `#[path = "../common/mod.rs"]`) as `use crate::common;`, never `mod common;`. A file left loose in `tests/` still builds, as its own binary, but costs a link and runs serially: keep one there only if it needs its own process (a `#[global_allocator]` or process-wide state) and say why in its header. A test over about 2 s goes behind `#[ignore = "prerelease"]`.

`cargo test -p wb-cli`: `tests/it/format.rs` runs `wb bench format` on temp files (in place through a temp file and rename, `--check`, CRLF to LF, a parse error leaves the file as it was and exits 4); `tests/it/cli.rs` runs the binary (`CARGO_BIN_EXE_wb`) and asserts stdout, stderr and exit codes: the primers, usage errors with their remedies, `check` on the five corpus files that check clean and on `peg.bench` (refused with `A007`/`A037`, as bench-check's README says), `--json`, a missing file, imports on disk; `run` with f64 results compared bit for bit with Rust's own arithmetic, a record result, a failure, a trap with its place, the step and depth budgets, and every usage error.

`tests/it/build.rs` runs `wb bench build` on temp files (a Program with and without problems, warnings, a file that does not check, a trap and a budget trap, a missing data file, `--json`, usage and `--help`). `tests/it/play.rs` runs `wb bench play` on the langplay dogfood leg (a demand clock) and on temp programs (a tick clock, a trap, a package): printed init and steps, `--json`, `--record` then `--replay`, a divergence, refused inputs, bad logs, usage and help. `tests/it/workbench.rs` runs `wb check`, `wb show` and `wb play` on copies of the designed camera and the survey placed beside their dogfood packages (see wb-commands' README for the cases). `tests/it/preview.rs` runs `wb preview` on `tests/fixtures/preview/tally.bench` (a survey's panels and a view, beside a copy of the kit's `view` package; its samples are states with no size): the report with each problem and fix, the picture against `tests/golden/preview-readout-narrow.png` (`UPDATE_GOLDEN=1` rewrites it; open it to judge), the naming of several pictures, every view on every sample with no view named, the refusal of the retired sized sample, a view's markup and gestures, `--json`, usage and the exit 2 and 4 refusals. `tests/it/kit_packages.rs` checks the kit's own packages through `kit/bench/packages/check.bench` with warnings denied, and shows that an edit without a rehash fails it (K006), and runs a view written against the `view` package (kit/bench/VIEWS.md) over a fixture state with `wb bench run`. `tests/it/packages.rs` runs `use "<name>"` against temp `packages/<name>/` folders it writes with `wb-package`'s hashes (a dev-time stand-in for a tool that writes them: see the traps).

`DiskHost` finds packages (`src/disk_packages.rs`): `use "<name>"` is `packages/<name>/` searched from the entry file's folder upward; the folder's files are read once and handed to `wb_commands::load_package`, which validates them. The manifest's `modules` go to the checker through `package_paths` / `package_file`. The checker says which package a `file` declaration belongs to, so `data_file(package, path)` reads a package's data from that package's own files and the entry program's from the disk (under the entry file's folder, links not followed); why a package was not found or was refused comes back through `package_notes`. `read_folder` lists a package folder for `wb package hash`.

`DiskHost` also serves data files: a `file` declaration's path is read from disk relative to the declaring file (as a `use` path is), and a glob lists its folder, so `wb bench check` refuses a data-name typo and a JSON file that does not decode (`tests/it/data.rs`). A file or folder that cannot be read counts as not held, so its names are taken unchecked. Each data file is read once and leaked (one command per process).

## Traps

- **A hand-written package fails K006 or K004** → `files` needs `sha256-<base64>` of every file: run `wb package hash <dir>` (tests compute them with `wb_package::hash_bytes`). (confirmed 2026-12-06)

- **A corpus test fails after a file under `scripts/bench-lang-trial/legs` moves** → the tests read those paths from the repository; update `legs()` and the names in `tests/it/cli.rs`. (confirmed 2026-12-04)
