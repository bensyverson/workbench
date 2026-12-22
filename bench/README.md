# bench: the Bench language

Bench is the kit's own small language for computation: values only, no references, failure as values, the same answer on every backend. This folder holds the language's spec. The implementation is Rust, in three crates ([the native definitions design](../project/2026-12-04-bench-native-definitions-design.md), [the migration plan](../project/2026-12-04-rust-core-migration-plan.md)); the JavaScript parser that used to live here was deleted 2026-12-04.

[`LANGUAGE.md`](LANGUAGE.md) is the spec. Every rule has an id (`[num.literal-place]`), and tests and diagnostics cite it; the crates `include_str!` it to check that each rule is covered. A language change edits the spec and its tests together. The trial drafts it came from are in [`scripts/bench-lang-trial/drafts/`](../scripts/bench-lang-trial/drafts/).

[`MODULES.md`](MODULES.md) is the spec for modules (stage 2: builders, name kinds, ranges, the `language` block, checks, files, params, ports), promoted from the `modules7` draft. Its ids follow the same rules and never repeat one of LANGUAGE.md's. The rule-coverage tests read LANGUAGE.md only; the module checker's tests will cite MODULES.md. Rulings still waiting for the main thread are marked **OPEN Q<n>** in it.

[`WORKBENCH.md`](WORKBENCH.md) is the spec for workbench files (stage 4: parts and typed handles, wires as data, params, the clock and the instant at 0, frames and edges, the page tree before stage 3, and what each of the retired JS workbench module's codes becomes). Its ids are `[wb.*]`, unique across all three files; the port per declared name and frames are MODULES.md's (`[port.each*]`, `[frame.*]`), pending in bench-check's coverage test until the stage 4 leaves build them.

[`VIEWS.md`](VIEWS.md) is the spec for views (stage 3: the `ui` block, typed nodes and attributes, gestures, key paths as targets, Grips, Controls, the drag, panels, and what each of the retired JS view module's W, wb-panel's G and the page's H codes becomes, whose table is [`VIEW-CODES.md`](VIEW-CODES.md)). Its ids are unique across all four files. The checker (`ui` block, `Control<R>`, `Path<T>`) and the interpreter hold it; the `view` package is its vocabulary, built in (`use view`); wb-ui's Grips, Controls, panels and the render check are later leaves.

[`HOST.md`](HOST.md) is the spec for the built-in `host` package (stage 2 of Chapter 2: how a Program reaches outside itself: a file a person gives it, the wall clock, values kept between visits, requests the host performs, each with a simulator for headless `wb run`). Its ids are `[host.*]`, unique across all the spec files; its checker refusals are A092 to A101 and the run's N026, listed in `wb help codes`. Each section is marked "Not built yet: leaf `<id>`" until its leaf lands. It replaces the draft in [`scripts/host-draft/`](../scripts/host-draft/README.md).

[`packages/`](packages/) holds the kit's own Bench packages, all built into bench-check (`crates/bench-check/src/builtin.rs`; `use <name>` needs no folder): these files are their text, and a package of several files (`png`, `json`, `space`) is loaded as a manifest package is, each file under its own path. `workbench` (the builder a workbench file chains; its handle types `Part`, `In`, `Out`, `Frame`, `Field<T>` and `Value` are the checker's own), `units` (common units against SI bases, as `frame` declarations), `view` (the vocabulary [VIEWS.md](VIEWS.md) specifies: nodes, attributes, gestures, Controls, panels), `shade` (shader helpers in Bench: `fract`, `clamp`, `smoothstep`, `pmod` over `f32` and `vec2f` to `vec4f`, `ihash`, `vnoise`, `fbm`; MODULES.md "The `shade` package"), `roots` (the real roots of a quadratic, cubic and quartic in Bench: `solveQuadratic` in its stable form, `solveCubic` and `solveQuartic` by bisection between the roots of the derivative, so a double root is found as a critical point; finite roots only, with a stated resolvability wall near 1e-7; [its README](packages/roots/README.md); [`scripts/roots-stress/`](../scripts/roots-stress/README.md) checks it against an exact reference), `march` (one time step of semi-implicit Euler, velocity Verlet and RK4 over any state, generic over the state, f64 and f32 steps; none picks a step size; [its README](packages/march/README.md)), `space` (camera bases, 3 by 3 matrices of columns, unit quaternions and placements, in `f64` and `f32`; a zero direction has a stated answer and a singular matrix's inverse is none; [its README](packages/space/README.md)) and `host` (the host's types, [HOST.md](HOST.md): `WallTime`, `localMs` and `localDay` so far). The standard library, written in Bench: `png` (decode and encode PNG files; [its README](packages/png/README.md)), `csv` (parse and write CSV files, RFC 4180; [its README](packages/csv/README.md)), `regex` (patterns over text, a subset of ECMAScript `RegExp`; [its README](packages/regex/README.md)), `text` (simple case mapping and caseless search; [its README](packages/text/README.md)), `date` (calendar math over local day numbers: the date of a day and back, the weekday, month lengths, added months and ISO `YYYY-MM-DD` text; [its README](packages/date/README.md)), `json` (parse JSON text to a `Json` value and print it back; [its README](packages/json/README.md)), `wav` (encode and decode WAV files: 16-bit PCM out; PCM 8, 16, 24-bit and 32-bit float in; [its README](packages/wav/README.md)) and `chance` (samples from uniform numbers the caller supplies: `normalPair`, `inDisk`, `onSphere`, `cosineDirection`, `hashUniform` and `intBelow`, never an `Rng`, f64 and f32 forms; [its README](packages/chance/README.md)). *(Corrected 2026-12-08: this said `view` and `shade` were found on disk, not built in. Corrected 2026-12-10: this said `png`, `csv`, `date` and `json` were on disk, found by name beside or above a program, not built in.)* `wb bench check --deny-warnings bench/packages/check.bench` checks them all; after editing one, `wb package hash bench/packages/<package>` refills its manifest.

| Crate | Does |
|---|---|
| [bench-syntax](../crates/bench-syntax/README.md) | the lexer and parser: source to a typed syntax tree, with the `E` codes below |
| [bench-check](../crates/bench-check/README.md) | names, declarations, types, then flow (narrowing, definite assignment): a checked tree, with the `A` codes and others |
| [bench-eval](../crates/bench-eval/README.md) | the reference interpreter every later backend is compared with |

`wb bench check <file>` and `wb bench run <file>` are the command-line face, with `wb bench build <file>` (build time: every top-level `let`, each Program's `check`) and `wb bench play <file> <log.json>` (run a Program's `init` and `step` from a scripted input log, printing `text`, outputs and a state hash per step; `--record` and `--replay` write and check a run's record; `wb bench play --help` shows the log's JSON shape) ([crates/wb-cli](../crates/wb-cli/README.md)). There is no JavaScript API.

## Codes

Syntax diagnostics (`bench-syntax`) use letter `E`. The codes and messages are in `crates/bench-syntax/src/codes.rs`; the other phases' are in their crates' READMEs.

| Code | Meaning | Fixit |
|---|---|---|
| E001 | Unexpected token; the message says what was expected. Four have their own words: `f32 in <lo>...<hi>` (a ranged `f32` is drafted and not built, `[range.type]`), an arm `=> return <v>` (an arm that returns is a block, `=> { return <v> }`), a builder field on a new line with no comma before it, and `and` or `or` where a statement ends (Bench's logic operators are `&&` and `||`) | |
| E002 | Unterminated string, Char literal or `{` interpolation | |
| E003 | Unexpected character, bad escape, or a lone `}` in a string | |
| E004 | Malformed number (underscore, suffix, `0x` with no digits) | |
| E005 | The edition line `bench 1` is missing, not first, or not edition 1 | inserts `bench 1` when missing |
| E006 | Module syntax (stage 2): `name`, `builder`, `language`, `file`, `...`, a field range | |
| E007 | A refused word: `throw`, `catch`, `do`, `guard`, `if let`; the tip names the replacement | |
| E008 | A line starts with a binary operator ([settle.lex-continuation]) | |
| E009 | Comparisons or `is` chained without parentheses ([decide.precedence]) | |
| E010 | `??` next to unparenthesized arithmetic ([absent.chain-fallback]) | |
| E011 | A unary minus directly on a `**` base ([decide.precedence]) | |
| E012 | A bad interpolation format (`:.<n>`, `:,` and `:,.<n>` are the formats) | |
| E013 | A semicolon ([lines.statements]) | deletes it |
| E014 | `..` without `<` ([loop.no-bare-range]) | |
| E015 | A pattern the language has no form for: nested, guarded, tuple, range, bare name ([settle.patterns]) | |
| E016 | A `use` after another declaration ([settle.namespace]) | |
| E017 | A block comment | |
| E018 | `else` on a new line ([settle.lex-continuation]) | |
| E019 | `..<` outside a `for` ([settle.for]) | |
| E020 | A top-level `var` ([lines.constants]) | |
| E021 | Too big to check: the tree is more than 150 levels deep, counting each link of a chain ([decide.too-big]) | |

## Traps

- **`wb package hash` is refused in an isolated agent worktree** ("runs a string through hash") → the harness reads `hash` as the shell builtin; call `wb package hash <dir>` from a one-line script file. (confirmed 2026-12-06)

[`BOOK.md`](BOOK.md) is the reference for a workbench's book (the `book/` folder beside the entry: the Quick Start, its live `wb:` links, the fences, and the `M` codes `wb check` gives). Its ids are unique across the five files.
