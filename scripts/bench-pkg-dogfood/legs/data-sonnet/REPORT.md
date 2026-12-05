# data-sonnet: report (final message, saved by the main thread)

1. Runs: 5. Run 1: 9 findings, all in sales.bench: `.derive(revenue, (r) => ...)` without the `make:` label; added it. Run 2: data.bench and sales.bench clean; check.sh crashed (`broken[@]: unbound variable`) with no broken files yet (a check.sh bug, fixed by the main thread); wrote the five broken files. Run 3: 1 finding: broken-step.bench refused by the checker (A036) before `check`; rewrote it. Runs 4 and 5: all passed. data.bench checked clean on its first run (460 lines).

2. Misleading diagnostics:
- Run 1, one mistake, three messages: `A012 derive needs the field make.` (twice for one site), `A012 derive is made with labels. tip: Write c: <value>.`, then cascades `A034 The type of r is unknown here.` and `A001 units is not defined here.` (and price, date). The `c:` tip pointed the wrong way: [case.new-name] puts the new name first unlabeled and labels the other fields; the tip should say "keep the name first and label the lambda: `make: (r) => ...`". The cascade made it look as if the column names were undeclared. Drop the duplicate A012 and the cascade.
- Run 3: `A036 > orders numbers, strings and Chars, found Col.Value and f64` for `.filter((r) => unwrap(r[revenue], (v) => v > 0.0 ...))` before the `.derive(revenue, ...)` that declares it. Correct, but a column typed only by a derive lambda's result has no type before that step, so the checker refuses the Program before `check` can say "read before it exists". [typed.declaring-field] says "before or after the step" and does not say this fails when the type comes from a lambda result. Reworked broken-step.bench to use a typed source column dropped by a group.

3. Fixes wished for: the missing `make:` label; the checker knew the step's field names and could have offered the edit.

4. Guesses: none marked; the checker accepted every spelling. Points the pages did not settle (all accepted): `number(c: new Col<f64>)` as a case's one field called `.number(units)`; `(Cells) -> T?` on a case with `new Col<T>` ([typed.declaring-field] shows `T?` only for a map field); `by: [Col]` beside a `[Col<T>: ...]` map; a function `count(g: Group)` shadowing core `count`; `t != none && t != ""`; `site(pl.step[i])` with a `for (t, pl)` loop variable; `site(p.table[t])` with a local key; `reads(f, Col)` with `f` a pattern binder.

5. Strains: none marked. Notes: sites cannot pass through a union item, so a step error points at the whole step, not the column inside the lambda; two map fields declare `Table` (source and table), so `p.source[t]` and `p.table[t]` are optional reads needing `if s != none`; one alias `Cells = [Col<T>: T]` with an empty cell absent was natural; the Program imports `count`, `mean`, `sum` and uses them by UFCS.

6. Reached for first: the lambda positional after the new name (refused, see 2); `if let` (used `unwrap` and `?.`; `r[date]?.slice(0, 7)` worked); avoided `?.toF64()` because LANGUAGE.md refuses `?.` on an optional-returning member.

7. The builder: easy; union lists kept declared order; nested builders in map fields clear; typed columns end to end with no strings "the best part"; `r[units]` is `f64?` and a `Col.Value` used as `f64` was refused.

8. Build time and run time: clear; `reads`/`site` kept in functions only `check` reaches. Unsure about the param: `param(50, in: 0...500)` is `Param<int>`, compared with an f64.

9. Ports and state: `pick: [Pick max 4]` direct; `out picked: String = ""` fine; tables recomputed in init and step; unverified since nothing runs.

10. Packages, files and data: `use "csv"`/`use "stats"` with no braces, then `csv.parseCsv`, `stats.sum`, worked; own `min`/`max`/`count`/`sum` shadowed without trouble; `file csvs: [String: String] = "data/*.csv"` plus `name CsvFile from csvs` gave a bare `sales`, `sb.file.entry` its text; the Program's `let sales` and the file name `sales` did not clash; no wb-package.json written (the folder is the package).

11. Would change: (1) [case.new-name]/[arg.name-first]: say every field after the declared name, a lambda included, is labeled, with a one-line lambda-step example; fix the tip. (2) [typed.declaring-field]: a name typed by a lambda result has no type before its declaring step. (3) check.sh's no-broken-files case. (4) LANGUAGE.md: nothing.

12. Difficulty 2. Counts: data.bench 460, sales.bench 29, broken-header 7, broken-step 10, broken-chart 9, broken-cycle 9, broken-unused 8; GUESS 0, STRAIN 0.
