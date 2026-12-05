# data-haiku: report (final message, saved by the main thread)

Files: data.bench (443 lines), sales.bench (25), broken-header 8, broken-step 13, broken-chart 12, broken-cycle 10, broken-unused 10. The leg said data.bench and sales.bench "changed on disk during my run from outside my edits (the harness notice said so)"; no other agent wrote to this folder, so this is most likely its own shell edits (unverified).

1. Runs: 3 check.sh runs plus one manual series. Run 1: 32 findings (2 in data.bench, 30 in sales.bench), from one missing import (`Table`) and two site paths. Run 2: "all passed", but all five broken files were refused for `A001 Table is not defined`, not their intended rule, which check.sh could not tell apart; fixed their imports and a missing `textColumn(date)`. Manual check/build: each broken file shows its intended problem (header: missingHeader plus an unused warning; step: missingColumn; chart: chartColumn; cycle: cycle x2 plus chartColumn; unused: warning). Run 3: all passed.

2. Misleading diagnostics:
- `A048 p.source[f] may be none here` at `site(p.source[f].numbers[i])`: reads as a value read needing a test, but a site path is not a value; the cause is that `Frame` is declared by two builder map fields (source, table), so the read is optional. Should say site paths need the entry's own path, or name the two declaring fields. Workaround: `site(p.source[f])`.
- `A001 Table is not defined here` (tip: "`data` exports it: write `data.Table`"): correct, but it cascaded into ~30 findings in sales.bench (A001 for orders, units, revenue, month; A034 "type of row is unknown"; A066 "month is not a Column this Program declares"). Only the first is the cause.
- `A034 The type of row is unknown here` (tip: write the lambda's types in a local let): wrong fix; the lambda's type comes from a case field whose type failed to resolve.
- `A066 month is not a Column this Program declares. Did you mean units?`: the name was declared by a derive that itself failed; the tip should say the declaration failed.
- broken-cycle.bench: `chartColumn ... the table has ` (an empty list): cyclic tables have no columns; should say the table is in a cycle.

3. Fixes wished for: a tip naming the exact `use` line for a missing import (`use "data.bench" { Analysis, Table }`); suppress or mark cascades after an unresolved name; offer `site(p.source[f])` when a nested site path reads an optional map.

4. Guesses (none marked in code): a row is `[Column<T>: T]` with an empty cell as an absent key (the pages don't say how to represent an empty cell); each table a record `Grid { columns: [Column], rows: [Row] }`, since a row map cannot list its typed keys; derive and aggregate lambdas return `T?`; a group key `[Column.Value?]` as a map key; aggregates named sum, mean, min, max and `rowCount()` (to avoid the `count` property rule), imported bare for UFCS (the pages don't say UFCS needs a bare import); `minUnits.value` in a lambda; an empty picked cell prints `-`; step recomputes all tables. Nothing runs init or step, so none verified.

5. Strains (none marked): every lookup by Frame name is optional since two builder fields declare it (a separate kind for sources would need a union for `from`); row cells as typed-name keys need a separate columns list; a source's columns as three typed record lists (numbers, texts, flags), since `[Column]` loses value types.

6. Reached for first: .filter, .map, .sorted, .join, .slice, .indexed(), .values, .flatMap, all as in the pages; avoided `g.count()` for the property rule; passing typed names as untyped `Column` accepted.

7. The builder: easy for `from` (once) and steps (union list); `[Frame: ...]` maps read well; `numberColumn: [new Column<f64>]` took a moment.

8. Build time and run time: unsure whether functions init/step call may call `reads`/`site` (they may not; only check and describe did).

9. Ports and state: `pick: [Pick max 4]` and `out picked: String` matched; the state needed defaults. Not run.

10. Packages, files and data: `use "csv"`/`use "stats"` with no braces worked; `file csvFiles ... "data/*.csv"` with `name CsvFile from csvFiles` and `s.file.entry` worked at build. Could not tell from the pages that functions a Program uses by UFCS must be pub and imported bare.

11. Would change: (1) the A048 site-path case; (2) the diagnostic cascade (one unresolved name, 30 findings); (3) check.sh passes a broken file refused for an unrelated reason: check each broken file's intended code; (4) MODULES.md: whether a site path may pass through an optional map read, and what to do when a name is declared by two fields; (5) how a record represents an empty typed cell.

12. Difficulty 4: the data model (typed names as row keys, per-entry types, optional cells) took most of the work; the checker helped more than it hurt, apart from the cascades. GUESS 0 marked (~8 listed), STRAIN 0 marked (3 listed).
