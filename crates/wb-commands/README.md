# wb-commands: the `wb` command line as a library

Each verb of the `wb` tool takes its inputs and answers with text and an exit code. It reads no file itself: whatever implements `Host` supplies the entry file and the files it `use`s, so the same verbs run from the `wb` binary ([wb-cli](../wb-cli/)), from a test with an in-memory host, and later from a page. It follows [the CLI design rules](../../project/agents/cli-design.md): a bare `wb` is a primer, help has no preconditions and shows an example, exit codes are the house table, errors say what to do next. Builds for `wasm32-unknown-unknown`.

```rust,ignore
use wb_commands::{Host, run_cli};
// `host` is any `Host`; the binary's reads the disk.
let out = run_cli(&["bench".into(), "check".into(), "optics.bench".into()], &host);
print!("{}", out.stdout);
std::process::exit(out.exit as i32);
```

## Verbs

| Command | Does | Exit |
|---|---|---|
| `wb`, `wb bench` | the primers: commands, verbs, the one command to run first | 0 |
| `wb bench check <file> [--json] [--deny-warnings]` | checks the file and every file it `use`s: rows `file:line:col CODE message` (and `  tip: ...`), or `ok <file>`; warnings (`W` codes: advice, shown once there are no errors) print in the same rows, then `ok <file>, N warnings`; `--json` prints `{"diagnostics": [...], "ok": bool}` with `wb-base`'s diagnostic shape, a `file`, a `severity`, and for a fix its `edits` and `applicability` (`safe` or `suggested`) | 0 clean or only warnings, 1 errors (or warnings with `--deny-warnings`), 4 file unreadable |
| `wb bench fix <file> [--suggested] [--dry-run]` | applies the checker's fix-its to a fixed point (`bench_check::fix`, at most 8 passes) and writes the changed files, imported ones included (never a package); rows `file:line CODE safe\|suggested`, then what remains; `--suggested` also applies suggested fixes, `--dry-run` prints the diff and writes nothing (`src/bench_fix.rs`) | 0 no error remains (warnings left over do not count), 1 an error remains, 2 usage, 4 file unreadable or unwritable |
| `wb bench build <file> [--json]` | build time, as the page does at load: checks, runs every top-level `let` once, then each Program's `check` and `describe` (`bench-eval`'s `Program::build`, default budget). Rows `file:line:col level code message` (and `  tip: ...`) then `N problems in <file>[, M warnings]`; or, when no problem is an error, the warning rows then `built <file>: N Programs (names)[, M warnings]` (`no Programs` for a file with none: its lets still ran). A file that does not check prints `check`'s rows and a stderr line. A trap prints as `run` does; a data file the host cannot serve is named with its path. `--json` prints `{"ok", "programs", "problems": [{program, code, level, message, tip, file, line, column}]}` plus a `trap` or `error` object where the build stopped (`src/bench_build.rs`) | 0 builds (warnings allowed); 1 an error problem, a trap, a data file error or findings; 2 usage; 3 a budget ran out; 4 file unreadable; 5 a kit bug |
| `wb bench run <file> <function> [<json args>] [--steps N] [--depth N] [--cells N]` | checks, then calls one function; `<json args>` is a JSON array of the arguments (see `bench-eval`'s `json` for the type mapping); the result is canonical JSON on stdout | 0 a value; 1 a failure (`{"failed": ...}` on stdout), a trap (code and place on stderr) or findings; 2 usage (unknown function, wrong argument count or shape, bad JSON); 3 a budget ran out; 4 file unreadable |
| `wb bench format <file> [--check]` | rewrites the file in place in the one canonical layout (`bench-syntax`'s `format`, see its README), comments kept; prints `formatted <file>` or `unchanged <file>`. CRLF becomes LF (`--check` calls a CRLF file a change); the write is a temp file and a rename. `--check` writes and prints nothing: exit 0 formatted, 1 would change. A file that does not parse (or whose formatted output would not parse to the same tree, `I001`: a formatter bug) is refused with its findings (the rows `check` prints, then a line on stderr) and left untouched | 0 written, unchanged or (`--check`) clean; 1 `--check` would change; 2 usage; 4 file unreadable or unwritable, or does not parse (`--check` cannot answer: not the clean negative 1) |
| `wb package hash <dir>` | fills `<dir>/wb-package.json`'s `files` with the sha256 of every file but the manifest and the dotfiles (`wb_package::file_hashes`), so a hand-written package loads. Prints `added`/`changed <path> <hash>` and `removed <path>` rows, then `hashed <manifest>: N files` (or `unchanged ...`); the manifest keeps its other keys in order, written as two-space JSON through `Host::write_file`. Then `check_package` runs: a package still not valid (no `modules`, say) prints its `K` findings on stderr (`src/package_hash.rs`) | 0 written or unchanged; 1 written but the package is not valid; 2 usage; 4 folder or manifest unusable (missing, not a JSON object, unwritable) |
| `wb bundle <file.bench>... --wasm <core.wasm> --out <page.html>` | writes the single-file page ([wb-bundle](../wb-bundle/README.md)): the page's code, the wasm as base64 and the named files; the one verb that writes a file (through `Host::write_file`) | 0 written; 2 usage; 4 a file unreadable or `--out` unwritable |

Exit 5 (environment) is for a program that cannot start for a reason that is not the user's input.

## Decisions

- **A trap is exit 1 unless it is a budget (`steps`, `depth`, `cells`), which is 3**: scripts can tell "the program stopped itself" from "the host's limit was hit".
- **A result nested deeper than JSON holds (256 levels) is exit 3** (`the result has no JSON form`), like a budget: it is a limit, and the program is fine.
- **The host gives the interpreter its stack**: `Host::stack_bytes` (default: what the default depth budget needs natively, the link-time stack in wasm). `wb` runs `run_cli` on a thread of that size, and a `--depth` the stack cannot hold ends in a `depth` trap, not a crash.
- **`<json args>` is one JSON array**, not one argument per word, so a record or list argument needs no shell quoting rules beyond the quotes around the array.
- **Columns in rows count from 1** (UTF-16 units, as an editor does); `--json` keeps `wb-base`'s zero-based `loc`.
- **`use "<name>"` is the folder `packages/<name>/`**, searched from the entry file's folder upward (the first folder found wins, as `node_modules` does), and validated with `wb-package`'s `check_package` plus "the manifest's `name` is the folder's" (K002). The host finds and reads the folder and says what went wrong through `SourceProvider::package_notes` (`PackageReport::notes`); `src/packages.rs` decides. A folder that is there but not valid is never skipped: the checker reports the package's `K` findings with their fixes at the `use` in place of `A005`; a name not found keeps `A005`'s message with a tip listing the folders searched. Passed over: a `--packages` flag, a folder beside the program only, an env var. A folder without a manifest is K001 (the folder is the match, not the manifest), and K023 warnings are not shown.
- **A package's data is the package's own file**: the checker asks the host for `data_file(package, path)`, so two packages (or a package and the entry's folder) that hold one relative path each read their own bytes. There is no clash to refuse.
- **`wb bench build` adds no budget flags**: `run`'s `--steps`, `--depth` and `--cells` are not mirrored; build uses the default budget. When a Program fails to build, `programs` in `--json` lists the Programs that have a problem (the build does not return the others).

- **Warnings are not findings for the exit code**: `check` and `fix` exit 1 on errors; a warning only does with `check --deny-warnings`. The count line says `N findings` for errors and adds `, M warnings`.
- **`fix` stops at its pass bound and says so on stderr**; it keeps what the passes did, prints what remains, and exits by what remains. Suggested fixes it did not apply, and fixes in a package, are counted on stderr.

## Tests

The verbs are tested by running the binary: see `crates/wb-cli/tests/cli.rs` (24 tests, on the trial legs' corpus files and on temp files for the error paths) `crates/wb-cli/tests/format.rs` (`wb bench format`: in-place write, `--check` exit codes and silence, a parse error leaves the file untouched) and `crates/wb-cli/tests/bundle.rs` (`wb bundle`: the page's contents, determinism, a `node --check` of its script, usage errors). `crates/wb-cli/tests/build.rs` (`wb bench build`: clean, warning-only, error problems, a file that does not check, traps, budget, missing data file, `--json`, usage) and `crates/wb-cli/tests/packages.rs` (`use "<name>"` from `packages/<name>/`: two-file package, upward search, qualifier clash, not found, K001/K002/K006 refusals, package data, one data path in two packages) and `crates/wb-cli/tests/package_hash.rs` (`wb package hash`: fills, idempotent, rehash, dotfiles, a hand-written package then found by `use`, refusals, usage). `crates/wb-cli/tests/warnings.rs` (`check` with warnings, `--deny-warnings`, the JSON) and `crates/wb-cli/tests/fix.rs` (`fix`, `--dry-run`, `--suggested`, imports, exit codes). `wb-core` calls `wb bench run` through an in-memory `Host`, so the page runs exactly what the command line runs.

## Traps

- **`wb bench run` exits 1 and prints findings** → the file does not check; `wb bench check <file>` shows the same rows. (confirmed 2026-12-04)
