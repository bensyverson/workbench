Files written: data.bench and sales.bench in this folder. check-modules.sh reported "GUESS: 8  STRAIN: 2".

1. Difficulty: 4 of 5. Each piece was expressible, but columns carrying types, optional cell reads, group keys and the comparator for sorting all needed workarounds that the pages do not describe.

2. Guesses:
- `Col.Value?` as a type in signatures and list types (`[[Col.Value?]: [Cells]]`, `cellText(v: Col.Value?)`). modules.md uses `<Name>.Value?` in prose only.
- `unwrap(a, b, (x, y) => …, else: false)`, a two-optional form with `else:`. The pages show `else:` only for one optional.
- `c[col] = v` where `col` is an untyped `Col` and `v` is a `Col.Value`. The pages cover copying `m2[c] = m[c]`, not assigning a value through an untyped name.
- Group key `[Col.Value?]`: no key type groups rows by several columns of mixed types. Needs a stated idiom.
- `for (n, _) in map`, using `_` in a map loop pattern. Not stated.
- `reads(f, Col)`: the second argument is the name kind as a bare value; not said a kind can be passed.
- A missing `returned` flag counts as not returned (`r[returned] != true`): a business choice.
- Empty text cell becomes `none`.
- Program's bare `sales` (let) and `sales` (CsvFile) share a spelling; relied on the "a name in a place typed <Name> is always that kind" rule.
- Program names of kinds such as CsvFile, Table, Col need not be imported by `use` braces.

3. Strains:
- The task's group row count is an int, so I listed `int` in `name Col<T in f64, String, bool, int> shared` by hand.
- `revenue` is derived in `big` and also used as a key of the `group` step in `monthly`. It had to be declared `shared`.

4. Where the pages misled me:
- "`<m>[<k>]` returns `<V>?`" applies to any map read, so a required column read in a lambda (`r[units]`) is optional. Every arithmetic use needs `unwrap`.
- `name … from <glob>`: `<n>.entry` as a String needed a second look.
- Pattern binding by name: "may leave some out" is one line and I initially expected positional matching.
- A derive's lambda needs a label (`value:`) because the new name comes first; followed the worked example's `make:`.

5. What I reached for first: `arr.filter`, `.map`, `.join` (accepted); `===` (fixed to `==`); `new Map()` (as `[K: V]()`); `Math.max` (dropped `Math.`); `arr.sort(cmp)` (as `sorted(less)`); a ternary (as `if … else`). A `text` hook name and a builder field `text:` look alike; the page should say they may match.

6. The builder: deciding forms was mostly easy: `source`, `table`, `chart` as `[Name: B2]`, `steps` as `[Union]`, `file`/`from`/`draws`/`mark` as once fields, columns as `[new Col<f64>]` in a nested SourceB. `.group(by:, make: [revenue: …, orders: …])` is dense.

7. Build time and run time: clear for the hooks. Unclear: whether `check` may call functions that call `reads`, and whether `loadSource` runs at build time.

8. Ports and state: `pick: [Pick max 4]` and `out picked: String` matched well. Reading a state map keyed by Table gives an optional. Recomputing every table in each `step` is wasteful, and the page gives no way to say "only when a param changed".

9. What I would change in modules.md, most important first:
   a. Say how a typed column read behaves for a required column, and show the `unwrap` idiom with an `else:` for two optionals.
   b. Say how to group by several columns of different types, and whether a name kind can be passed to `reads`.
   c. Add an `int` column type (or say a name's type list is open to any type).
   d. Say whether a `shared` name may appear as a map key in a second step.
   e. Say whether a hook name may match a builder field name.
   f. Say whether the Program must import name kinds or only builders and functions.

10. Types the Program decides:
- `name Col<T in …> shared` with `[new Col<f64>]` in a nested builder gave each column its type at the declaration site, and the lambdas read them with the right types.
- The map `[Col<T>: T]` as a type alias (`Cells`) was the best fit for rows.
- Where it fell short: every read is optional; sorting by "any type" needed a two-optional `unwrap` with `else:`; grouping by several mixed-type columns forced a key of `[Col.Value?]`; generic helpers over "any column" fell back to `Col.Value`, losing the type. Declaring and reading columns is strong; the mixed-type collections (group keys, sort comparators, row writes by untyped name) are where the Program stops deciding types.
