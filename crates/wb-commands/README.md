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
| `wb bench run <file> <function> [<json args>] [--steps N] [--depth N] [--cells N]` | checks, then calls one function; `<json args>` is a JSON array of the arguments (see `bench-eval`'s `json` for the type mapping); the result is canonical JSON on stdout | 0 a value; 1 a failure (`{"failed": ...}` on stdout), a trap (code and place on stderr) or findings; 2 usage (unknown function, wrong argument count or shape, bad JSON); 3 a budget ran out; 4 file unreadable |
| `wb bench format <file> [--check]` | rewrites the file in place in the one canonical layout (`bench-syntax`'s `format`, see its README), comments kept; prints `formatted <file>` or `unchanged <file>`. CRLF becomes LF (`--check` calls a CRLF file a change); the write is a temp file and a rename. `--check` writes and prints nothing: exit 0 formatted, 1 would change. A file that does not parse (or whose formatted output would not parse to the same tree, `I001`: a formatter bug) is refused with its findings (the rows `check` prints, then a line on stderr) and left untouched | 0 written, unchanged or (`--check`) clean; 1 `--check` would change; 2 usage; 4 file unreadable or unwritable, or does not parse (`--check` cannot answer: not the clean negative 1) |
| `wb bundle <file.bench>... --wasm <core.wasm> --out <page.html>` | writes the single-file page ([wb-bundle](../wb-bundle/README.md)): the page's code, the wasm as base64 and the named files; the one verb that writes a file (through `Host::write_file`) | 0 written; 2 usage; 4 a file unreadable or `--out` unwritable |

Exit 5 (environment) is for a program that cannot start for a reason that is not the user's input.

## Decisions

- **A trap is exit 1 unless it is a budget (`steps`, `depth`, `cells`), which is 3**: scripts can tell "the program stopped itself" from "the host's limit was hit".
- **A result nested deeper than JSON holds (256 levels) is exit 3** (`the result has no JSON form`), like a budget: it is a limit, and the program is fine.
- **The host gives the interpreter its stack**: `Host::stack_bytes` (default: what the default depth budget needs natively, the link-time stack in wasm). `wb` runs `run_cli` on a thread of that size, and a `--depth` the stack cannot hold ends in a `depth` trap, not a crash.
- **`<json args>` is one JSON array**, not one argument per word, so a record or list argument needs no shell quoting rules beyond the quotes around the array.
- **Columns in rows count from 1** (UTF-16 units, as an editor does); `--json` keeps `wb-base`'s zero-based `loc`.
- **A package (`use "name"`) is not found on disk yet**: packages are stage 2's; a `use` of one is `A005`.

- **Warnings are not findings for the exit code**: `check` and `fix` exit 1 on errors; a warning only does with `check --deny-warnings`. The count line says `N findings` for errors and adds `, M warnings`.
- **`fix` stops at its pass bound and says so on stderr**; it keeps what the passes did, prints what remains, and exits by what remains. Suggested fixes it did not apply, and fixes in a package, are counted on stderr.

## Tests

The verbs are tested by running the binary: see `crates/wb-cli/tests/cli.rs` (24 tests, on the trial legs' corpus files and on temp files for the error paths) `crates/wb-cli/tests/format.rs` (`wb bench format`: in-place write, `--check` exit codes and silence, a parse error leaves the file untouched) and `crates/wb-cli/tests/bundle.rs` (`wb bundle`: the page's contents, determinism, a `node --check` of its script, usage errors). `crates/wb-cli/tests/warnings.rs` (`check` with warnings, `--deny-warnings`, the JSON) and `crates/wb-cli/tests/fix.rs` (`fix`, `--dry-run`, `--suggested`, imports, exit codes). `wb-core` calls `wb bench run` through an in-memory `Host`, so the page runs exactly what the command line runs.

## Traps

- **`wb bench run` exits 1 and prints findings** → the file does not check; `wb bench check <file>` shows the same rows. (confirmed 2026-12-04)
