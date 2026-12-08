# The position query and fix-its in place: design

*2026-12-08, leaf `PnQ1lk` (where69). Items 1 and 2 of [the environment vision](2026-12-08-environment-vision.md), under its rule that no environment feature exists only in the UI: a core query first, a `wb` verb over it, the page paints it later (not in this leaf).*

## What is built

- **The query is a library, `crates/bench-query`.** It reads a `bench_check::Checked` and nothing else: no I/O, no text rendering, no kit vocabulary. `query(&checked, Place) -> Result<Answer, Miss>`, where a `Place` is a byte offset in one of the checked files or a declaration's name. The answer holds spans and `FileId`s, so the page can paint from it with its own offsets and the verb prints from it. Why a crate of its own and not a module of bench-check: bench-check's README is already 70 KB, and the query only reads the checked tree's public side tables; a crate keeps that seam honest. Why not wb-commands: the verb is an adapter, and the page will call the query without going through command text.
- **The verb is `wb bench at <file> <place> [--json]`**, a read verb beside `wb bench check`. It checks the file as `check` does (packages found the same way) and prints the answer as rows.
- **The in-page agent gains `at(place)` and `fix()`.** `at` runs the verb on the file in force. `fix()` applies the checker's safe fixes to the file in force with `bench_check::fix` (the engine `wb bench fix` runs), then writes through the same build-first path as `edit`.

## The place

`<place>` is one of:

| Form | Means |
|---|---|
| `<line>:<col>` | in the file named, line and column from 1 (columns in UTF-16 units, as findings print them) |
| `<path>:<line>:<col>` | in a file of the program by the path a finding prints (`packages/fm/types.bench:22:3`), or the entry's own path, so a finding's place can be pasted as is |
| `<name>` | a top-level declaration: a `let`, function, record, enum, union, builder, name kind (the entry's own first, then every other file; several in other files is an error listing each) |
| `<name>.<member>` | a record's or builder's field, an enum's member, a union's case, a function's parameter |
| `<path>:<name>` | a name in one file, when the bare name is ambiguous |

The node at an offset is the smallest one whose span holds it: an expression, a local's declaration, a declaration's name, a field or an enum member. A column just past a word counts as on it, as an editor's caret does; a column in a comment holds nothing. On an argument's label the node is the value it labels. A member's or a step's own span starts at the front of the chain before it, so the answer's place is narrowed to `.<name>` (`.op`), which is also the span findings are matched against.

## The answer

Rows, one fact each, keys fixed, absent rows omitted:

| Row | Holds |
|---|---|
| `at <path>:<line>:<col>  <kind>  <source>` | the node found and its text, cut to 60 characters |
| `type <T>` | the expression's type where it stands (a range kept where the checker keeps one) |
| `slot <owner>.<field>: <T> [= <default>]` | what the place takes: the parameter, record field or builder step the value fills, with its declared type |
| `range <lo>...<hi>` | the range of the slot's type, or of a `param(…, in: …)` |
| `unit <text>` | a param's `unit:`, or the unit or frame a declared type is tagged with (`@ <F>`) |
| `doc` | the `///` lines of the slot, else of what the name resolves to, else of its owner (`doc (<Owner>)`) |
| `declared <path>:<line>:<col>  <name>` | where the name or slot is declared: a package's file by the path findings print, `kit:<package>.bench` for a kit package's Bench source (built into `wb`; the release ships no `kit/` folder, so no repo path is printed), `core  <name>` for a core signature |
| `step <path>:<line>:<col>  <Builder>.<field>: <T>` | inside a builder chain's step: the builder's field in the package's `builder` |
| `rule [<id>]` | each rule id a finding at the place cites |
| `fits <what> of <type>` then `  <item>  <detail>` rows | enum members or union cases the place takes; the names of a kind (those this declaration writes, or a data kind's names from its file); a record's fields not given in this call; a chain's steps that can still be called, with how many times each has been |
| `finding <CODE> <severity> <message>`, `  tip: …`, `  edit <line>:<col>-<line>:<col> "<text>"  safe\|suggested` | each finding whose range meets the node, with its machine-applicable edits |

`--json` is one line with the same facts: `place`, `kind`, `text`, `type`, `slot`, `range`, `unit`, `doc`, `declared`, `step`, `rules`, `fits`, `findings` (wb-base's diagnostic shape with `file` and `applicability`, as `wb bench check --json` has it).

Exit 0 when something is there, 1 when nothing is (blank, a comment) or a name is not found (near names on stderr), 2 usage (a line past the end, an ambiguous name listing every candidate), 4 the file cannot be read.

### Four places

The rows below are the verb's real output, from the repo's root (`cargo run -p wb-cli -- bench at …`, 2026-12-08).

**A builder step's value**: `wb bench at examples/fm-synth/fm-synth.bench 19:17` (the `14.0` of `.op(m, ratio: 14.0, …)`). The field has no `///` of its own, so the record's doc is shown, marked `(OpSpec)`; the one field this call leaves out is what fits:

```
at examples/fm-synth/fm-synth.bench:19:17  literal  14.0
type f64
slot OpSpec.ratio: f64 in 0...24 = 1.0
range 0...24
doc (OpSpec) One operator: its pitch (a ratio of the note, or a fixed Hz that ignores the note: `none` follows the note), its level (a modulator's modulation index), feedback,
    detune in cents, how much the key's velocity scales the level, and its envelope.
declared examples/fm-synth/packages/fm/types.bench:23:3  ratio
step examples/fm-synth/packages/fm/fm.bench:22:3  Fm.op: [Op: OpSpec max 8]
fits fields of OpSpec
  fixed  f64 in 1...12000? = none
```

**A let's name**: `wb bench at examples/lens-bench/lens-bench.bench objdist` (the same answer at `16:5`, the name in the text):

```
at examples/lens-bench/lens-bench.bench:16:5  let  objdist
type Param<f64>
range 150...1000000
unit mm
doc Object distance
    How far in front of the first vertex the object is; 1000000 stands for infinity.
declared examples/lens-bench/lens-bench.bench:16:5  objdist
```

**An enum case**: `wb bench at examples/playground/playground.bench 16:11` (the `.none` of `.clock(.none)`). The enum is the kit's `workbench` package's, so the declaration is in its built-in Bench source:

```
at examples/playground/playground.bench:16:10  case  .none
type Pace
slot Workbench.clock: Pace = .display
doc (Pace) What steps the composed run ([wb.clock]). A part's own audio clock paces it by the device ([wb.audio]), so there is no
    audio case here.
declared kit:workbench.bench:75:29  none
step kit:workbench.bench:112:3  Workbench.clock: Pace
fits members of Pace
  display
  none
```

**A call of a kit function**: `wb bench at crates/wb-cli/tests/fixtures/at/kit.bench 6:11`, on `smoothstep` from the kit's `shade` package (at `6:26`, its second argument, the row `slot smoothstep.edge1: f32`):

```
at crates/wb-cli/tests/fixtures/at/kit.bench:6:10  name  smoothstep
type (f32, f32, f32) -> f32
doc A smooth step from 0 at `<edge0>` to 1 at `<edge1>`: `t * t * (3 - 2 * t)` of `<x>`'s place
    between the edges, held to 0 ... 1. `<edge0>` below `<edge1>`; equal edges give `nan` or a step.
declared kit:shade.bench:34:11  smoothstep
```

And a finding with its edit, at `10:13` of the same file (`return xs.count()`):

```
at crates/wb-cli/tests/fixtures/at/kit.bench:10:12  member  .count
finding A018 error `count` is a property: write `<x>.count` without parentheses.
  tip: Remove the parentheses.
  edit 10:18-10:20 ""  safe
```

## A safe fix

A safe fix is a diagnostic's edits marked `Applicability::Safe`: the checker promises they keep what the program means (`[decide.fix-its]`; the table in [bench-check's README](../crates/bench-check/README.md#fix-its-and-applicability)). Suggested edits are a likely intent the author confirms; the agent's `fix()` never applies them, as `wb bench fix` does not without `--suggested`. `fix()` writes only the open file: edits in a file it imports or in a package are counted in the answer and left. The text it writes is built first like every agent write, so a fix that leaves the file not building changes nothing.

## Passed over

- **Verb name.** `wb bench what` (reads well, but is a question word, not a verb), `wb bench hover` (an editor's word, and the answer is not only for a hover), `wb bench query` or `inspect` (vague: every read verb queries), `wb bench explain` (it would overlap `wb help <CODE>`). `at` names the one argument that matters, and `wb bench at <file> <place>` keeps the house's verb, target, args order.
- **A byte offset as the place.** The page has one, a person and a model have a line and a column; the library takes offsets, the verb takes what findings print.
- **A tolerant parse, so a half-typed line answers.** Completion's job (vision item 7); this query answers on the last checked tree, and a file that does not parse answers its findings and what the parse kept.
- **The value now** (the card's fourth fact). It is the run's, not the checker's, and the run is not in the editor core; the page joins it in when it paints.
- **`fix(<place>)` for the agent.** One finding's fix is the page's button; the agent fixes the file and reads what remains. Un-park if blind legs want to fix one place and leave another.
- **The agent applying edits from `wb bench check --json` text.** It would parse the command's JSON back and could not tell the open file's path from an imported one's; `bench_check::fix` is the one engine and already knows.
