Files written: data.bench and sales.bench in this folder. check-modules.sh passes with nothing flagged. It reports GUESS: 13, STRAIN: 2.

## 1. Difficulty
3 of 5. The design fit the task well. The cost was the type-level semantics of per-entry `T` (aliases, generics, `Col.Value`), which the pages state only by example.

## 2. Guesses
- **`pub type Row = [Col<T>: T]`** and `var row: Row = []` as the empty map. Settled by: one line saying whether an alias like this is a plain map, and whether `[]` is its empty value.
- **`State` field `frames: [Tab: Frame] = []`**: `[]` as a map default. Settled by: a stated rule for the empty map literal in field defaults.
- **`group(by: [Col], …)` called as `by: [month, region]`**: a case field holding existing names. modules.md shows only `[new Name]` and `[Name: T]` for case fields. Settled by: a row in the Builders table for `[<Name>]` (not `new`).
- **`sort(by: Col, descending: bool = false)`**: a union case field with a default. Settled by: saying case fields take defaults as record fields do.
- **`put<T>(row: inout Row, col: Col<T>, v: T?)` with `row[col] = v`**: how a generic function's `T` meets the alias's per-entry `T`, and whether `inout Row` works. Settled by: a worked generic function that writes into a typed-name map.
- **`[[Col.Value?]: [Row]]` as a grouping map**: a list of optional cell values as a map key. Settled by: saying whether an optional is allowed in a `Col.Value` key (the page names `Col.Value` alone or in a list).
- **`out[c] = v` with `c: Col` and `v: Col.Value`**, and `key.push(row[c])`. The page says only that `m2[c] = m[c]` copies. Settled by: stating plain assignment of a narrowed `Col.Value` into a `Col`-keyed map.
- **`cols + [col]`** where `col` is a `Col<T>` and `cols` is a `[Col]`. Settled by: a line that a literal of typed names is a `[Col]`.
- **`site(p.source[s].number[i])`**: a path indexing a map by a name and then a nested list by an int. Settled by: listing the allowed path shapes.
- **`Report(… at: at)`**: I copied the problem's `at` into the Report myself. Settled by: saying whether the kit does it.
- **An empty cell in the picked row prints as `-`**, as the text hook does. This is a task gap, not a pages gap.
- **`param(50, in: 0...500)`** gives a `Param<int>`, and comparing its `.value` with an `f64` is fine. Settled by: saying how `param`'s literal types.
- **Private `Col`, `Tab` and similar** are fine in a `pub builder` and `pub fn` signature. I made `Col`, `Row` and `Group` `pub` where a `pub fn` mentions them. Settled by: a rule on private types in public signatures.

## 3. Strains
- **`size(g) -> f64`**: I wanted `count` returning `int`. A column is `f64`, `String` or `bool` only, so a row count has to be `f64` (my own `T in` list could add it).
- **Three near-identical loops in `check`** for the number, text and flag columns of a source. I wanted one loop over all columns, but `site(…)` takes a path from `p`, so each field needs its own loop and no helper can build the `Site`.

## 4. Where the pages misled you
- **"Complete as written ... with no type parameter on the function around it"** sits next to `fn get<T>(m: [Name<T>: T], c: Name<T>)`, where `T` visibly is a function type parameter. I could not tell whether those two uses of `T` are the same, so I avoided generic functions over whole `Row`s.
- **"A typed name goes where a `<Name>` is expected"** I read as covering `[col]` list literals. The page doesn't say so, so I guessed.
- **"A step that declares a name takes the name first"** I first read as only for `[Name: T]` fields. It also applies to a case field `new Name<T>`, and that took me a re-read.
- **"A pattern names the fields it binds"**: for a single-field, unlabeled case such as `filter((Row) -> bool)`, the bound name is a guess. I used my own name, as the `keep` example does.

## 5. What you reached for first
- `try`/`catch` and `if let` did not come up.
- I reached for a `String` key to group by (joining cells with a separator, as I would in JS). I replaced it with a list of `Col.Value?`, because rule 3 forbids a string standing for a column.
- I reached for `r.units` or `r["units"]` for a cell. The pages give `r[units]` with a bare name, which I used.
- I reached for `let _ = f(...)` to ignore a result, then restructured `build` to fill an `inout` map instead.

## 6. The builder
Field forms came easily: `[Src: SourceB min 1]`, `[Tab: TableB]`, `[Chart: ChartSpec]`, a `Step` union list for ordered steps, an `Origin` union for the start, and `[new Col<T>]` per type for source columns. The Program reads the way I expected and nearly like the task's prose. A bare name picks the case of a union written with one name per case; a `name … from <glob>` kind needed no declaration by the Program; a nested `SourceB()` chain declared its columns for the whole Program. Awkward: source columns are three fields (`number`, `text`, `flag`); I wished for one list field that accepts all three types.

## 7. Build time and run time
- A Program lambda calling `g.sum(revenue)` was clear.
- I was unsure whether `unwrap(…)` and `minUnits.value` count as captures. I decided no.
- `site(…)` and `reads(…)` are only legal in `check` and what it calls; my helpers called from `check` I assumed qualify.
- Nothing told me a param change calls `step` with empty ports; I assumed the `demand` clock does it.
- A cycle in the Program would loop `build` at run time. I added a depth guard anyway, since the types don't know `check` already refused it.

## 8. Ports and state
- `pick` was easy: `Pick { table: Tab, row: int }`, `[Pick last 4]`.
- `out picked: String = ""` set inside `step` was easy. I wished `out picked = …` could read from a function.
- `text(st, p)` using `p.table.keys` to walk tables in the Program's order worked.

## 9. What you would change in `modules.md`
1. Add the missing `[<Name>]` (existing names, a list) row to the Builders table and say whether a case field of that type is written `[a, b]`.
2. Say how a generic function's `T` relates to an alias's per-entry `T`, with one worked function that writes into `Row`. Say whether a literal `[col]` of typed names is a `[Col]`.
3. List the allowed `site(…)` paths, and say whether the kit fills `Report.at` from the problem's `at`.
4. Let a helper receive a `Site` (or a path) so one function can cover the three column fields of a source.
5. State that union cases may default their fields, and what an unlabeled single-field case binds in a pattern.
6. State the `Col.Value` rules: optional keys, assigning a narrowed value, and `Col.Value?` in a list.
7. Tell people that `[]` is the empty map where the type is known, in state defaults too.
8. Add `int` to a typed name's listed types as a normal example.

## 10. Types the Program decides
- **Names that carry a type** worked well. `r[units]` is an `f64?` and `r[returned]` a `bool?`, so `unwrap(r[units], r[price], (u, pr) => u * pr)` feels typed in the Program with no string standing for a column. `y: Col<f64>` made a chart's y column a number column by type.
- **The map whose values take their key's type** (`[Col<T>: T]`) is right for a row. The problem is the surrounding vocabulary: nothing says a `Col.Value` can be assigned into a `Col`-keyed map, and that is what grouping needs.
- **A `(Row) -> T?` lambda per column** worked: `derive(month, make: …)` makes `month` a `String` column with nothing declared.
- **Generic functions for columns** fell short: `put<T>(row: inout Row, …)` may or may not be legal; no spelling for a typed `min`/`max` over any ordered column.
- **Aggregates and clashes:** the clashes (`min`, `max`, `count`) were easy: a bare `use "stats"` and `stats.min(…)`, my own `min`, and a Program that imports only the names it uses.
