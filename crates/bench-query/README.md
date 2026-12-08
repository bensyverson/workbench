# bench-query: what is at a place

Given a checked Bench program and a place in it (a byte offset in one of its files, or a declaration's name), answers what is there: the node, its type with its range and unit, its `///` doc, where it was declared, the builder step it fills, the rule ids its findings cite, what fits there, and the findings on it. It reads a `bench_check::Checked` and nothing else: no I/O, no text rendering, no workbench's vocabulary. `wb bench at` prints it ([wb-commands](../wb-commands/README.md)); the page will paint it. Design and the four example answers: [the position query](../../project/2026-12-08-position-query-design.md). Builds for `wasm32-unknown-unknown`.

```rust,ignore
use bench_query::{Place, query, offset_of};
let c = bench_check::check("patch.bench", &text, &sources);
let byte = offset_of(&c, bench_check::FileId(0), 19, 17).unwrap(); // line and column from 1, columns in UTF-16 units
let a = query(&c, Place::Offset { file: bench_check::FileId(0), byte })?;
// a.slot: the field the value fills; a.step: the builder field of the step it is in; a.fits: what else fits
let b = query(&c, Place::Name { file: None, name: "Settings.gain" })?;
```

## API

| Item | Does |
|---|---|
| `query(&Checked, Place) -> Result<Answer, Miss>` | the answer for a place; never panics |
| `Place::Offset { file, byte }`, `Place::Name { file, name }` | a byte in a file of the program, or `<name>` / `<name>.<member>` (a field, enum member, union case or parameter), `file` limiting the search |
| `Answer { file, span, kind, ty, slot, range, unit, doc, declared, step, rules, fits, findings }` | `span` the node (for a member or a step, `.<name>` onward, not the chain before it); `ty` the type where it stands as source writes it; `slot` the `Slot { owner, name, ty, default, site }` a value fills (parameter, record or case field, or builder field); `range` the slot's or the param's bounds; `unit` a `param(…, unit:)` or a declared type's `@ <F>` tag; `doc` a `Doc { text, of }`, `of` naming the owner when the thing has no doc of its own; `declared` a `Site { name, origin, at }`; `step` the builder field of the step the node is in; `rules` the `[x.y]` ids the findings cite; `fits` `Fits { kind, of, items }`; `findings` indexes into `Checked::diagnostics`; `degraded` set when the file does not parse and the answer is from the parse alone (a function's parameter: name and place, no type) |
| `NodeKind`, `DeclKind`, `FitsKind` (`Members`, `Cases`, `Names`, `Fields`, `Steps`), `Origin` (`Program`, `Package(name)`, `Kit(name)`, `Core`) | what the answer's parts are |
| `Miss::{Nothing, NotFound { near }, Ambiguous(sites)}` | blank or a comment; no declaration of that name (names within two edits); several files declare it |
| `offset_of(&Checked, file, line, column)`, `file_by_path`, `origin` | a line and column (from 1, UTF-16 columns) as a byte; a file by the checker's path; where a file comes from |

## Decisions

- **A crate of its own** (2026-12-08, leaf `PnQ1lk`): the query reads only the checked tree's public side tables, so it sits beside the checker rather than in it (bench-check's README is already 70 KB) or in wb-commands (the page will call it without command text).
- **Parents are rebuilt per query** (`parents.rs`): the checked tree keeps children, not parents. One walk of one file per query (its cost is not measured), and no index is kept between queries. Un-park a cached index if the page queries on every caret move and a profile shows the walk.
- **A name's declaration is where the program declares it**: a Program's own name (`env: tine`) lands on the step that declares it (`.env(tine, …)`); a data kind's name (`name <Kind> from <file>…`) lands on the kind, and its names come from `Checked::data_names` when the host served the file.
- **Doc order**: the thing's own `///`, then its slot's (the field it fills), then its owner's (an enum's, a name kind's, the record's), each marked with the owner it came from.
- **Steps that fit** are listed only where the node is itself builder-valued (a step, its name, the chain's start, a `let` of a chain), not for every value inside a step, so a value's answer stays about the value.
