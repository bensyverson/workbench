# Report: data workbench with two packages, Haiku (modules round 6), condensed by the main thread from the leg's final message

`check-modules.sh`: no flags; GUESS 6, STRAIN 3 (it lists four more guesses it left unmarked).

1. **Difficulty 5/5.** Each piece was specified, but they interact (typed names, per-entry `T` maps, union steps, optional reads, `reads`), and one lambda needs all of them at once.
2. **Guesses (6).** `use "csv" { parseCsv, Row as CsvRow }` (does `as` rename a type alias?); a case's `(Cells) -> T?` (shown only for map fields); `String(<file name>)` gives the stem; assigning an optional read into a map leaves the key absent on none; calling a function value bound by a pattern or `for`; `param(…)` is `Param<f64>`. Unmarked: `reads` on a stored function value (the page says "a lambda's body"); a pattern with every field left out (`.filter => …`); a map keyed by a list of `Column.Value?`.
3. **Strains (3, plus one).** Every cell read optional, so almost every lambda needs `unwrap`; a group key is a list of optional values; `let sales` and the CSV `sales` share a spelling ("works, reads badly"); tables recomputed on every path (no cache).
4. **Misled.** Whether a union case's `new` field counts as "the one builder field keyed by it"; whether a case-level `T` and a per-entry `T` are one thing; `reads` on a stored value.
5. **Reached for first.** `Math.*`, `Map` constructors, `Cells()` before `[]`.
6. **The builder.** `[new Column<T>]` clean, one typed call per column; step union reads well, in order; the group's `agg: [revenue: …]` declares by key, which works only because the name is `shared`, and nothing in the group line says so.
7. **Build and run time.** Unsure whether a top-level `let` may call a module function reading a `file`; whether a Program lambda may call the module's `pub` helpers taking a `Group` (took the `use` list as the answer).
8. **Ports and state.** No friction.
9. **Would change.** (1) how a row of typed cells is read: a column known to exist still reads optional; a `.get` form or a row type with declared columns would remove most `unwrap` noise; (2) what `reads` accepts; (3) a file name's text; (4) a list of optionals as a map key; (5) whether `as` renames types; (6) a case's `new` field rule beside the builder-field rule.
10. **Types the Program decides.** The Program decides kinds and types through `new Column<f64>` and `T?` lambdas, checked per name; a table's column list is not a static type, so checking a read is split between the Program's names and the module's `check`.
11. **Names from two packages.** Renamed `stats`' `min`/`max` on import (`minOf`, `maxOf`) and `csv`'s `Row` to `CsvRow`; didn't import `count`. Wanted a `use` that prefixes a whole package's names, rather than one `as` per function; each rename is one more name a reader tracks.
