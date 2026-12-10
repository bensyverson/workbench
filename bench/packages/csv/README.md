# csv: parse and write CSV files (RFC 4180), in Bench

`use csv { parse, write, Table }`. A CSV text in, rows of fields out, and the way back. A bad file is a failure value that names its 1-based line, never a trap. Written entirely in Bench, so it gives the same rows on every engine.

```
use csv { parseTable, write, Table }

fn report(text: String) -> String fails {
  let table = try parseTable(text)          // the first row is the header
  let rows = table.rows.filter((row) => row[0] != "")
  return write(Table(header: table.header, rows: rows).rows)
}
```

`csv` is built into the checker, as `png` is (`crates/bench-check/src/builtin.rs`): `use csv` needs no `packages/` folder, in `wb`, in the page and in an artifact. After editing a file here, `wb package hash bench/packages/csv` refills the manifest; the checker holds the new text at its next build.

## API

| Name | Does |
|---|---|
| `parse(text) -> [[String]] fails` | the whole file in one call |
| `begin(text)`, `next(&r, maxRows)`, `isDone(r)`, `progress(r)` | the same parse as a `Reader` value, advanced a bounded number of rows per call |
| `parseTable(text) -> Table fails` | `parse` with the first row as the header; fails when there are no rows at all |
| `write(rows) -> String` | rows back to CSV text |
| `Table { header, rows }`, `Reader` | the types (`Reader`'s fields are the package's own: read it only through the functions) |

Failures are `String`s that say what is wrong and name the line, 1-based: "line 3: the quoted field that opens here is never closed", "line 2: text follows the closing quote of a field", "line 2: a quote inside an unquoted field". After a failure, a `Reader` must not be read again, as with a `png` Decoder.

**Parsed:** RFC 4180's grammar. Fields quoted or bare; inside quotes a doubled `""` is one quote and a comma, CR or LF is content; line ends are CRLF or LF and mixing them is fine; a trailing line end or none both give no empty last row; an empty input gives no rows. Fields are never trimmed, and rows may hold different numbers of fields — ragged is not a failure; a Program checks if it cares. Two rulings RFC 4180 leaves open, pinned here: a lone CR (not followed by LF) is content, not a line end; a blank line is a row of one empty field (`"a\n\nb\n"` parses to `[["a"], [""], ["b"]]`). **Refused, with a failure value:** a quote that is never closed (naming the line its quote opens on), any character between a closing quote and the next comma or line end, and a bare quote inside an unquoted field (a quote opens a field only when it is the field's first character).

**Written:** fields joined by commas, every row ended by CRLF, a field quoted only when it holds a comma, a quote, a CR or an LF, with its quotes doubled. `parse(write(rows))` gives `rows` back, and `write([])` gives the empty text.

## Files

`csv.bench` is the whole package. Only what `export` marks is the package's API.

## A large file

Two budgets bound a call: 10,000,000 steps and 10,000,000 memory cells. The step cost: a 1 MB file — 37,038 rows of `Adams,John,"123 Main, St"` — parses in `parse` in **1,964,000 steps**, about two steps a code point. Measured by bisecting `--steps` (to within 1,000) on wasm and confirmed equal on the IR and LIR at the boundary (`1964000` passes, `1963000` traps, on both), 2026-12-09, M5 Pro, wb built debug:

```sh
cargo run -p wb-cli -- bench run bench/tests/csv/tests.bench checkBig --engine wasm   # builds the 1 MB file itself
cargo run -p wb-cli -- bench run bench/tests/csv/tests.bench checkBig --engine wasm --steps 1964000
```

Of the two, cells bind first in one call: `parse` holds the whole text and its rows, so at the default budgets a 2 MB file of the same shape parses and a 3 MB one traps `cells`. Past that, keep the `Reader` in a Program's state and call `next` once a step, which gives each slice its own budget: 5 MB (185,190 rows, 2,000 a step) reads to the end, and 6 MB traps `cells` in `begin`, which holds the text's code points (`wb bench play` on a `.tick` Program, wasm, 2026-12-10, debug build):

```
state { r: Reader? }             // sketch: begin it when the file arrives
try next(&r, 100000)             // each call; stop when isDone(r)
```

Check a file's size where it arrives, and say so when it is over. `progress(r)` goes from 0.0 to 1.0, by position in the text. A call of `maxRows` of 0 or less reads nothing.

## Tests

[`bench/tests/csv/tests.bench`](../../tests/csv/tests.bench) has the checks; `crates/wb-cli/tests/it/csv_package.rs` runs each on the tree walker, the IR, the LIR and wasm, and wants every list empty. The 1 MB input is built inside `checkBig` from a repeated row, not committed.

## Traps

- **`use "csv.bench"` from a test file says the file "is not part of a package"** → test through `use csv { ... }` (a program under `bench/` finds `packages/csv` above it); only `export` names are visible that way.