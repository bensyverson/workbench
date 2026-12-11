# bench-check: Bench's checker

Bench source in; a checked tree and diagnostics out. Two passes. The type pass does names, declarations and types: what every name means, what type every expression has, which function every call is. The flow pass (`src/flow/`) runs after it and reads its tree: narrowing, definite assignment, all-paths-return, `inout` overlap and lifetime, must-mark for failing calls. The interpreter (`bench-eval`) reads it too. The language is [bench/LANGUAGE.md](../../bench/LANGUAGE.md); its rule ids (`[num.no-mix]`) name the tests. Built on `bench-syntax`'s arena tree and `wb-base`'s diagnostics; no I/O, no dependency beyond those two, builds for `wasm32-unknown-unknown`.

```rust
use bench_check::{check_source, check, codes, MemorySources};

// One file.
let ok = check_source("bench 1\nfn double(x: int) -> int {\n  return x * 2\n}\n");
assert!(ok.ok());

// A refusal has a code, a message and a tip.
let bad = check_source("bench 1\nfn f(n: int, x: f64) -> f64 {\n  return n * x\n}\n");
assert!(bad.codes().contains(&codes::NUM_MIX));

// Several files: the caller answers where `use` finds them. Nothing here reads a disk.
let files = MemorySources::new().with_file("lib.bench", "bench 1\npub fn double(x: int) -> int { return x * 2 }\n");
let c = check("main.bench", "bench 1\nuse \"lib.bench\" { double }\nfn f() -> int { return double(2) }\n", &files);
assert!(c.ok());
```

## API

| Item | Does |
|---|---|
| `check(entry_path, entry_text, &dyn SourceProvider) -> Checked` | checks the entry file and every file and package it `use`s; never panics |
| `check_source(text)` | one file with no imports |
| `check_with_core(entry_path, entry_text, &dyn SourceProvider, host_decls)` | `check` with signatures added to the core file, written as the core's are (`fn name(x: T) -> U {}`), which the host that runs the program answers itself (`bench_eval::Program::set_host`); the in-page agent's `wb` verbs are such functions ([wb-agent](../wb-agent/README.md)) |
| `checks_on_this_thread()` | how many checks (`check`, `check_with_core`) this thread has made (a thread-local, so parallel tests do not see each other): tests read it to hold an operation to the checks it needs (wb-core's `tests/it/rebuild_counts.rs`) |
| `SourceProvider { file(path), package(name), package_paths(name), package_file(name, path), package_notes(name) }` | what the caller implements: text for a file path (already resolved against the importing file's folder, `[decide.file-imports]`) or a package name; a manifest package of several files answers `package_paths` (the `.bench` paths its manifest lists) and `package_file`, and `use <name>` loads all of them (`[decide.package-exports]`); the other methods default to `None`. `data_file(package, path)` gives a data file's bytes and `data_glob(package, pattern)` lists a glob's files, each by a path resolved like a `use` path (against the declaring file's folder), and `package` is the package whose file declares it (`None` for the entry program's own files), so two packages that hold one path each read their own (the checker keys data by (package, path)):  what a `file` declaration reads (`[settle.data-checked]`), `None` when the host holds none (the names are then unknown and any identifier is taken, the build reads the file). `MemorySources` is an in-memory one (`with_file`, `with_package` for one file, `with_package_files` for a manifest, `with_data_file` for the entry program's, `with_package_data_file` for a package's; its `data_glob` is `None` until it holds any data file, then definitive: a pattern that matches nothing lists no name, so every name read from it is a typo). `OrderedMap<String, Vec<u8>>` (wb-package's `Files`) is a provider too: a path is a file when it is UTF-8 and data always, with no package names; a host that resolves a manifest's modules wraps it. `glob_stem(pattern, path)` is the glob match hosts share. `package_notes(name)` is how a host says why `use <name>` found no package (where it looked, what is wrong with the folder it found): each `PackageNote { code, message, tip, severity }` (`PackageNote::error` / `::warning`) becomes a finding at the `use`, an error in place of `A005`; a note on a package the host did load (`package_paths` answers) is reported once, at its first `use`, normally as a warning; and the codes are the host's own, outside this crate's registry |
| `Checked { data_files, data_bytes (the raw bytes of each `file <c>: Bytes`, `[file.bytes]`), files, types, core_file, const_order (the `let`s and `file` declarations, each after what it needs), diagnostics, builders, languages }` | `ok()` (no errors: warnings do not count), `warnings()`, `codes()`, `file(id)`, `decl(DeclRef)`; file 0 is the entry, the core library is the last file. `builders` holds each builder's `StepSig`s (one per field, in field order); `languages` each `language` block's `LanguageInfo { decl, root, hooks }`, a `HookInfo { name, span, index, sig, first_local }` per hook: the hooks share the block's local numbering, so a hook's parameters start at `first_local` (what `bench-eval` needs to build and run a Program) |
| `CheckedFile { path, package, pkg, text, parsed, decls, bodies, exprs, patterns, stmts, narrow_uses }` | one file: its `bench_syntax::Parsed` and the side tables below; `expr(id)`, `ty(id)`, `pattern(id)`, `stmt(id)` |
| `FileDiagnostic { file, diagnostic }` | a `wb_base::Diagnostic` and its file; sorted by file, then start byte; the parser's findings are included |
| `Types`, `TyId`, `TyKind` | the interned types; `types.show(t)` writes one as source does |
| `visit::{Visitor, walk_file}` | every expression, pattern, statement and declaration reachable from a file's root, in source order (ids cannot be made outside `bench-syntax`, so a reader finds them by walking) |
| `codes::CODES`, `codes::registry()`, `codes::NUM_MIX` ... | the codes (below) |
| `CheckedFile::aliases`, `CheckedFile::alias(type_node)` | each type name written in a file that stands for an alias, by its syntax node: the alias declaration it means there (its own file's, or an import's), so a reader follows an alias chain without looking the name up across files (two packages may each declare a `type` of one name) |
| `CheckedFile::tags`, `CheckedFile::tag(type_node)`, `FrameTag { kind: TagKind, rate, frame }` | each tagged type written in a file (`<T> @ <F>`, `[frame.tag]`) by its syntax node: what its erased type lost, for the composition to compare on ports (`[frame.ports]`) |
| `Checked::part_frames(language_decl) -> &[String]` | the frames and units a part of a `language` block can name as `<part>.frame.<frame>` (`[frame.decl]`, `[frame.unit]`): the frames its package declares, then each `use`'s, by name or, for a `use` with no braces, every exported frame of the used file (a brace import gives only its names, not the whole file through its qualifier). The one list a handle path is checked against and a host prints; wb-workbench's record reads it |
| `Checked::view_reads(name) -> StateReads` | what the view or panel `name` of a `ui` block, with the frame it draws in, reads of its state (`reads.rs`, leaf `loRuJ5`): `Paths` of record field indices written off its first parameter (`st.pl.pt` is one path; a property or an index ends a path where it stands; none under another; empty when it names no state), or `Whole` when the parameter is used any other way (passed on whole, matched, bound) or no view has the name. A host keys a view's redraw on those parts of the state and the text (wb-core's `drawn_on`), so a view whose parts did not move is not drawn again (`tests/it/state_reads.rs`) |
| `DeclInfo::Frame(FrameInfo { dims, base })` | a `frame` declaration read: its axes (`None` for a unit) and the unit it is measured in with its scale |
| `Res::Handle(HandleInfo { part, kind, port, name, field })`, `HandleKind`, `Res::HandlePrefix`, `Res::HandleCase { case, union, inner }`, `TyKind::Handle(Handle)` | a workbench file's typed handles (below): a part, `<part>.in.<port>`, `.out.<port>`, `.frame.<frame>` or a port's `.<field>`, the front of such a path, and a bare handle or slider that picks its union's case |
| `fix(entry_path, entry_text, &dyn SourceProvider, &FixOptions) -> Fixed` | applies the checker's edits to a fixed point (below); no I/O: the caller writes `Fixed::files` |

## The checked tree

**Side tables keyed by the syntax tree's own ids, not a second tree.** Each file keeps its `Parsed` (arena, spans, doc comments) and the checker fills `exprs: Vec<Option<ExprInfo>>` indexed by `ExprId::index()`, `patterns` by `PatternId`, `stmts` by `StmtId`. A reader walks the syntax tree it already knows and looks each node up. Why, against a parallel typed arena: one source of truth for spans and shape, so the interpreter and the flow pass cannot disagree with the parser about what a node is; no second set of node kinds to keep in step; the checked information stays small (`ExprInfo { ty, res, short }`). Ids are per file, so anything that crosses files is a `DeclRef { file, index }` (the declaration's place in `parsed.file.decls`).

| Table | Holds |
|---|---|
| `exprs[e] = ExprInfo { ty, res, short }` | the type where the expression stands (a literal already has its place's type), and `res`, what it resolved to; `short` marks a link of a `?.` chain (it gives `none` when the part before it did; its `ty` is optional) |
| `Res::Local(LocalId)`, `Const`, `Func`, `CoreFn` | a name's binding: a local of the declaration, a constant, a function used by name, a core function used by name |
| `Res::Call(CallInfo)` | a call: `target` (`Fn(DeclRef)`, `Core(DeclRef)`, `Value` (a function value: a parameter, a local, a lambda), `With`, `Convert(ty)`, `CharOf`, `StringFrom`, `BytesOf`, `SetOf`, `ListOf`, `Vector(n)`, `VectorF(n)`, `VecToF32(n)`, `VecToF64(n)`, `Unwrap`, `Clamp`, `RangeConvert`, `Site` (`site(<path>)`, `args[0]` the path), `Reads(<kind>)` (`reads(<f>, <Name>)`, `args[0]` the function)), `args` positional with the receiver of a call on a value first (`ufcs`), `type_args` for a generic call, and `fails`, what a failure of the call carries |
| `Res::Make`, `EnumMember`, `Field`, `TupleItem`, `Property`, `VecComponent`, `Index`, `Lambda`, `Match` | a record or union case made with labels (field index, expression, in written order), an enum member, a record field, a tuple item, a computed property (`count`, `first`, `chars` ...), a vector component, an index kind, a lambda (its parameter locals, return and failure types, captures), a `match` and what it matches |
| `Res::Chain(<builder>)`, `Step(StepRes { field, case })` | a builder chain's start `<B>()`, and a step that fills a builder field: the field's index, and the case's for a union-list field (the call's arguments are the item, as the field's `StepForm` says). A step function's call is a `Call` (with the chain so far as `args[0]`, a `new` parameter's step too). The outermost call of a chain keeps its own `Res` |
| `Res::Name`, `NameCase { case }`, `NameEntry`, `NameFromText` | a name a Program or module code writes (its text at run time), a bare name for a union of names (the case its kind picks), `<n>.entry`, `<Name>(<text>)` |
| `Res::Qualifier`, `Ctor`, `Callee` | a callee or qualifier that is not a value: a file qualifier (`ty` is `Error`), a type name that is called (`ty` is what it makes), the callee of a call on a value (`ty` is the function's type) |
| `patterns[p]` | `Wildcard`, `Case { decl, index, binders: (field index, LocalId) }`, `EnumMember`, `Literal`, `Ok(binder)`, `Failed(binder)` |
| `stmts[s]` | `Let(locals)`, `For { locals, source }`, `Match(kind)` |
| `decls[i]` (parallel to `parsed.file.decls`) | `Fn(FnSig)`, `Record`, `Enum`, `Union`, `Alias { ty }`, `Const { ty }`; defaults are `ExprId`s in the declaring file |
| `bodies[i]` | the locals of declaration `i`: parameters, `let`s and `var`s, loop names, lambda parameters, pattern binders, numbered in declaration order, with `kind`, `ty`, `mutable`, `late_init` |

**Types** are interned (`TyId`: equal types, equal ids), nominal for records, enums and unions (`Record(DeclRef)` is the whole identity, so a type may contain itself), aliases resolved away (`[settle.aliases]`: an alias names the same type), `Param(n)` for a generic function's type parameters. `Never` is the type of `fail(...)`, `Unit` of a function that returns nothing, `Error` of an expression that already has a finding (it fits everywhere and stays silent, so one mistake is one finding).

### What the flow pass reads

Seams, each tested, and `src/flow/` consumes each:

- `CheckedFile::narrow_uses`: expressions typed `T?` that are used as a `T` (a name, a field path or a map read of such, `[absent.narrowing-places]`). The typing accepts them; flow must prove each narrowed at that point and refuse the rest. A call result used as a `T` is refused here, with the tip to put it in a `let`.
- `LocalInfo::late_init`: a `let` with no value. Assigning it is allowed here; flow checks it is assigned exactly once on every path (`[settle.definite]`).
- `CallInfo::fails`: every call's failure type. Flow checks that a failing call is marked `try` or taken apart with `match` (`[fail.must-mark]`). This crate checks that `try` and `fail` sit in a function that fails with the same type.
- `LambdaInfo::captures`: the enclosing locals a lambda reads, for `[decide.capture]` and `[inout.one-place]`.
- `Res::Match(kind)` and `PatInfo`: which arms return, for `[rec.match-ends-function]`.

### The flow pass

`flow::run` walks each function once, and each hook of a `language` block as the function it is (the hooks share the block's locals), in source order, carrying a `State`: the places known not to be `none` (`facts`), the `let x: T` locals assigned on every path (`must`) and on some path (`may`), and `dead` (the path ended in `return`, `break`, `continue` or `fail(...)`; code after it is never wrong). A branch walks on a copy and the paths join (facts and `must` intersect, `may` unites; a dead path adds nothing). Modules: `place.rs` (a name, field path, map read or element as a comparable `Place`, with overlap), `state.rs`, `stmt.rs` (paths, loops, definite assignment), `expr.rs` (narrowing uses, conditions, lambdas, marks), `inout.rs` (one place, lifetime).

- **Narrowing** (`A048`): every `narrow_uses` entry must be a fact at that point. A condition opens places by `!= none`, `== none` (either side), `!`, `&&`, `||`, parentheses; `&&`'s right side sees the left's true facts, `||`'s the left's false facts; `if`/`else if`/`else`, an `if` expression and `while` bodies see the test; an early exit leaves the other branch's facts. A Program name opens a read it keys like a constant does (`key_of` tags it `name:<spelling>`, `place.rs`): declared once and never assigned ([name.once]), so no assignment, key change or call ends its narrowing. An assignment to a place that contains or is contained in a fact's place, a change to a map key a fact reads, an `inout` pass, or a changing call ends it. A loop drops every fact its body (and a `while` test) changes from the loop's start. A lambda body starts with the facts at its creation (it holds copies).
- **All paths return** (`A050`): a function (or block lambda) with a value type must end dead. A `while`/`for` never ends a path; an `if` without `else` does not; a `match` whose every arm ends does.
- **Definite assignment** (`A052`, `A053`): a read of a `let x: T` needs it in `must`; its block's live end needs it assigned; assigning when it is in `may`, or inside a loop deeper than its declaration, is refused. One finding per local.
- **Must-mark** (`A049`): a call with `fails` must be the operand of `try` or a `match` subject. The edit adds `try ` (parenthesized when the call is the object of `.` or `[`) only where the function's own failure type equals the call's.
- **`inout`** (`A051`): per call, a place passed `inout` may not overlap a place any other argument reads (names and paths read inside it, a lambda's captures as whole variables); then its narrowings end. The receiver of a core changing call is exempt (`[decide.changing-call-reads]`: `xs.push(xs.count)`). Storing or returning an `inout` parameter copies it and is fine (`[decide.inout-copies]`); a lambda changing a captured variable (`A042`) is the type pass's.
- **Skipped declarations**: a declaration with a type finding in it is not walked (its locals and calls are half known, and a second finding would break one-mistake-one-finding).

## Names and the core

A file's names: its own declarations, what `use "<file>.bench" { a, b as c }` imports, and the qualifiers its `use`s give (`lib` for `use "lib.bench"`, the last path segment without `.bench`). A bare name means a local, else the file's own or imported declaration, else the core. Two sources giving one name is refused only when the name is used (`A004`); `<qualifier>.<name>` or `as` says which. `core.<name>` reaches the core past a shadow. A file with a parse error is not checked; its names still exist (as refused declarations), so a use of one elsewhere stays silent.

**The core is a typed table written as Bench declarations** (`src/core_table.rs`): empty-bodied `fn` signatures and three constants, parsed and resolved like any file as the last file of the program (`Checked::core_file`). A name may have several declarations: the core is overloaded by its first argument's type (`[decide.core-builtins]`), your code is not (`A003`). A call picks the first overload whose first parameter takes the first argument, checking the first argument that is not waiting for a place (a literal, `[]`, `none`, a lambda). What a signature cannot say is a list of names in the same file: `push` takes any number of items; `map`, `filter`, `flatMap`, `reduce`, `any`, `all`, `find`, `findIndex`, `sorted`, `List` and `unwrap` accept a lambda that fails and then fail with its failure type, all lambdas in a call with one type (`[decide.failing-lambdas]`). Constructors (`Set`, `Bytes`, `String`, `Char`, `vec2` to `vec4`, `vec2f` to `vec4f` (also the conversions between the two kinds), the number conversions, `List`), `unwrap` and `with` have typing rules of their own (`src/ctor.rs`, `src/sigcall.rs`).

**Generic calls are inferred in two phases** (`[decide.inference]`, `src/sigcall.rs`): the arguments that are not lambdas and not waiting for a place, left to right, unify with the parameter types; then the lambdas, whose parameter types are now known and whose bodies fix the rest; then what waited (a literal takes its parameter's type, `[]` and `none` the place's; float literals go first so `same(1, 2.5)` is `f64`); a type still unsettled is `A024`. A call's result place never settles a parameter. **A literal that waits for a lambda may be a float** (`[decide.reduce-literal]`): when a lambda needs a type parameter only an integer literal would settle (`xs.reduce(0, (a, b) => a + b)`), the lambda is checked with the literal as `int`; if that is refused it is checked again with the literal as `f64` (findings, locals and narrowing uses of the first try are forgotten first), and the second is kept only if it is clean. The second try is bounded by a budget per declaration (a retry spends it, a clean first try does not), so nested ones cannot double each other's work. A named function that fails goes to the core's pass-through functions as a failing lambda does.

## Severity and warnings

A diagnostic is an error or a warning (`wb_base::Severity`; each code's is in `codes::CODES`). **`Checked::ok()` is true when there is no error**: a warning is advice, never a refusal, and the interpreter runs a program that only warns. Warnings are the `W` codes, made by `src/advice.rs` from LANGUAGE.md's advice entries, and only on a program with no errors (advice on code that does not check is noise), and only for files the user can edit: a package's own warnings are not reported (`CheckedFile::package`). A warning fires only where it is true on the whole program as written; an entry that cannot be checked without false positives has no warning.

| Code | Rule | Warns when | Fix |
|---|---|---|---|
| A069 | a union of names written with its case (`.<case>(<n>)`) where the bare name is the one form, or a bare name given to a union that is not a union of names (`[settle.name-union-shape]`); the edit writes the bare name |
| A070 | `reads` or `site` called from a run-time hook or a function nothing build-time calls (`[check.build-only]`, `[decide.build-only-code]`) |
| A071 | `site(<x>)` of anything but a path of fields and indexes from a builder value (`[check.site]`) |
| A072 | a `step` parameter or state `out` field that is no port: an event port with no `max`/`last`, an item that is no record or union, a port holding a function, a name used twice, a second `Time` or `Rng`, a per-case limit (`[<Union> max <n>, <case> max <m>]`) naming no case, a case twice, a case over the total or under 1, or written anywhere but an event input's type (`[port.*]`, `[port.case-max]`) |
| A073 | a kit type made, opened or printed by hand: `Site(...)`, `Rng(...)`, `.(...)` for a `Site`, `Rng` or param record, `<rng>.state`, `<site>.id`, a `Site` in `{...}`, or the core records `ParamF64`/`ParamInt` written as types (a param is `Param<T>`) (`[settle.kit-types]`) |
| W001 | `[inout.read-vs-change]` | an `inout` parameter is never changed: no assignment to it or a part of it, and it is not passed on as `&<name>` (a core changing call's receiver counts) | remove `inout` (suggested: callers then lose their `&`, which `A013` fixes safely) |
| W002 | `[fail.prefer-optional]` | a private (not `pub`) function that `fails` and gives a value that is not already optional, called at least once, never used by name as a value, and every call is a `match` subject whose `.failed` arm does not read the reason | none: rewriting the body is not mechanical |
| W014 | `[rec.prefer-match-expression]` | a statement `match` (`src/advice_match.rs`) whose every arm is one statement: the same place with the same `=` or compound operator, or `return <value>`. Not when an arm has more than one statement, the arms differ, the place names an arm's own binding or holds a call (with a call in the subject), or a comment lies in the text the fix-it replaces | safe: `<place> <op> match <v> { … }` or `return match <v> { … }`, each arm's block replaced by its value; for a `let <x>: <T>` with no value and nothing but whitespace before the `match`, `let <x>: <T> = match …` |

Not warned: shadowing a core name at its declaration (`[call.local-shadows]` allows it; `A007` tips about it where it causes a mismatch); `[js.table]` (every row is a spelling that is already an error, or valid Bench; some errors, such as `const`, do not yet tip toward the Bench form).

## Fix-its and applicability

A diagnostic with edits carries an `Applicability` (`wb_base`, never a bool): **`Safe`** keeps what the program means; **`Suggested`** is a likely intent the author should confirm. It is an argument of every `err_edits`, so a new fix-it cannot be added without choosing one; `tests/it/fixits.rs` has a test per fix-it naming it. `--json` carries it as `applicability` beside `edits`.

| Fix-it | Applicability | Why |
|---|---|---|
| `A013` add or remove `&` | safe; removing `&` from a place through `m[k, default: v]` is suggested | the callee's parameter says which; a `default:` place inserts its key even when the callee changes nothing, so dropping the `&` can change what the program returns |
| `A014` remove `try` from a call that cannot fail | safe | `try` did nothing |
| `A018` remove `()` from a property | safe | the only reading that checks |
| `A049` add `try` | safe | the function already fails with that type; the value is used as written |
| parser: remove `;`, add the `bench 1` line | safe | |
| `A034` write a literal constant's type (`let <x>: String = "<s>"`; `int`, `f64`, `bool` likewise) | safe | a literal has one type; no edit for any other value |
| `A002` spell a built-in type with its own capitals (`Int` to `int`, `string` to `String`); import a type a used package exports (the same edit as `A001`) | suggested | the name may have meant another type |
| `A009` write the nearest value the range holds in place of a literal outside it | suggested | the author may have meant the range to change instead |
| `A084` insert `use view` after the file's last `use` (or its edition line) when a `ui` block finds no `view` package | suggested | the file may import the package under a path this check cannot see |
| `A033` add `()` to a function used as a property | suggested | another member may have been meant |
| `A012` write a value's label (`derive(revenue, make: (r) => ...)`) | suggested | the first field no label and no earlier value takes is the likeliest, not the only one |
| `A001` import a name another file exports (into that `use`'s braces, or a new `use` line after one without braces) | suggested | the name may be a typo of another that file lacks |
| `A045` remove an `inout` default | suggested | a caller may rely on the default |
| `A046` remove an expression statement | suggested | the author probably meant a change |
| `A007` rewrite a top-level `param(...)`'s integer literals as float ones, where a `Param<f64>` field reads its `let` | suggested | it changes the slider's type; only for a `let` with no written type whose `param` is in the file being checked |
| `A065` add `pub` to a top-level `let` of a language's root builder whose chain declares names | suggested | it makes the `let` a Program; only the first refused name in the chain carries it |
| `W001` remove `inout` | suggested; none when a call in this file passes a `default:` place | every caller, in files this one cannot see, must lose its `&` |
| `W014` write the `match` as an expression | safe | the arms are the same values, in the same order, in one place; the place holds no call, so it means the same before or after the subject; the result is checked again by `fix` like any edit |

**`fix`** (`src/fix.rs`) checks, applies every diagnostic whose edits are trusted enough (`FixOptions::up_to`) and do not collide with an earlier one in the pass (same start, or overlapping: the later waits a pass), checks the new text, and repeats. At most `max_passes` (`MAX_PASSES`, 8) passes apply something; if the next check would still apply edits, the loop stops with `Stop::PassLimit`, keeps what the passes did and reports `remaining`. `Fixed` has the changed files (entry first, `before` and `after`), what was applied (file, code, line, applicability), and the counts of edits not applied because they were `Suggested` or in a package (a package is not a file; only the entry and files the provider answers for by path are written). The caller writes the files; `wb bench fix` is one.

## Codes

Letter `A` (the parser's are `E`; `J` is reserved; warnings are `W`). `codes::CODES` holds each with a title; every refusal has a message, and a tip where a fix is obvious. Seventeen carry machine-applicable edits, all in the table above (and the parser's two, `E` codes) (`[decide.fix-its]`; `tests/it/fixits.rs` applies each to the source, checks again and asserts the code is gone and the program checks; the edits of `A002`, `A009` and `A084` are applied in `checker_messages.rs` and `rev64_msgs_probes.rs` instead), among them a missing or stray `&` (`A013`), a property called with parentheses (`A018`), a `try` on a call that cannot fail (`A014`, remove `try`), a function used as a property (`A033`, add `()`: only a core function that takes nothing more), an `inout` default (`A045`, remove it), an expression statement that is no call (`A046`, remove its line; no edit when it holds a call, whose effects the removal would drop) a failing call without a mark (`A049`, add `try`), a literal constant with no type (`A034`, write it), a `Param<int>` slider `let` read where a `Param<f64>` goes (`A007`, float literals) a non-`pub` Program `let` whose chain declares names (`A065`, add `pub`) and a comparison across number types (`A008`, `compare.rs`: one side wrapped in the other's type, Safe when the conversion is exact, Suggested when it may trap; an optional or a literal side is never wrapped). `try (<call>)` is accepted: the parentheses are peeled to find the call.

| Code | Meaning |
|---|---|
| A001 | a name that is not in scope (the tip names a qualifier that exports it) |
| A002 | an undeclared type name (the tip offers the built-in spelled with other capitals, or says a used package exports it: `<T>` is exported by `<pkg>`, add it to that `use`'s braces, with the import as the edit) |
| A003 | two declarations of one name in a file (types, functions, constants share one namespace) |
| A004 | a name two of your sources give, used without saying which |
| A005 | a `use` of a file, package or name that is missing, or private (`Gives`, `Step`, `Edit` and `edit` of `view` say they are drafted in VIEWS.md and not built) |
| A006 | files that import each other in a cycle |
| A090 | a package named in quotes, `use "<package>"`: a package is named bare, `use <package>`; the fix (Safe) rewrites it, and the package still loads so other findings show (`[lines.imports]`) |
| A007 | a value of one type where another is expected (the tip says so when the value is a bare name of a local that shadows a core name, `[call.local-shadows]`: it names the local's line and `core.<name>`) |
| A008 | two number types in one operation |
| A009 | a literal that does not fit the type its place needs (outside a range: the nearest in-range literal is the edit) |
| A010 | no function of that name takes this first argument |
| A011 | the wrong number of arguments |
| A012 | a missing, repeated or unknown label (records, union cases, `with`; a function takes none) |
| A013 | an `inout` parameter passed without `&`, or `&` on a plain parameter (edits) |
| A014 | `fail` or `try` where the function cannot fail |
| A015 | `== none` on a value that is not optional |
| A016 | an optional of an optional |
| A017 | `<s>.length` |
| A018 | a property called with parentheses (edit) |
| A019 | `{...}` of a type it cannot print, a format for a non-number, `.<n>` past 100 places, a hex pad past 16 digits, or a hex format on a float |
| A020 | `<m>[<k>] += <v>`, or a changing call (`m["a"].push(2)`) on a map read: both need `default:` |
| A021 | a condition that is not `bool` |
| A022 | a `match` that leaves a case uncovered |
| A023 | a duplicate arm, or an arm after `_` |
| A024 | a generic call whose arguments do not settle its types, or a lambda parameter they leave untyped |
| A025 | an operation on a type parameter that only allows moving and `==` |
| A026 | assignment to something that is not a `var` place (a member of a value whose type was refused names that type and its A002, not a computed property), or a changing call (`push`, ...) in a `?.` chain (`[decide.optional-chain-change]`) |
| A027 | `for` over a set, a string or a non-collection |
| A028 | a list or map `max` that is not a literal or constant, or a literal longer than its place allows |
| A029 | an integer `**` with a negative literal exponent |
| A030 | an alias or a record that contains itself |
| A031 | a constant that depends on itself or calls a failing function |
| A032 | a generic or overloaded function used by name without a place, or a function stored or returned |
| A033 | a field, member or case the type does not have |
| A034 | an expression whose type the place does not give (`[]`, `none`, `.case`, an untyped lambda, a constant with no type; the tip for a lambda also gives `let <f>: gpu (vec2f) -> vec4f = ...` where `surface` is in scope. Nothing follows an unknown lambda parameter: arithmetic on it and a core call of it are unknown too); a `let` whose value holds leading-dot cases no place types is one finding at the `let`, with the tip `let <name>: <Type> = ...` (a tuple pattern: `let (<a>, <b>): (<Type>, <Type>) = ...`); it says "its value holds N leading-dot cases", never that the value is one (a call may hold them) |
| A035 | `?.` or `??` on a value that is not optional |
| A036 | an operator on a type it does not take |
| A037 | a pattern that does not fit what is matched |
| A038 | a local declared twice in one scope |
| A039 | `break` or `continue` outside a loop |
| A040 | a declaration, or a type parameter, named like a built-in type or `core` |
| A041 | failure types that differ, or a failure type that is not an enum, union or record |
| A042 | a lambda assigning a variable from around it |
| A043 | nesting deeper than 150 |
| A044 | a generic function that leads back to itself at a growing type (polymorphic recursion, `[decide.polymorphic-recursion]`) |
| A045 | an `inout` parameter with a default (edit) |
| A046 | an expression statement that is not a call (edit, unless it holds a call) |
| A047 | the same constant key twice in a map literal |
| A048 | an optional used as a plain value where no test has ruled out `none` (flow) |
| A049 | a failing call neither marked `try` nor taken apart with `match` (flow; edit) |
| A050 | a function that gives a value, with a path that ends without returning (flow) |
| A051 | a place changed by a call and named again in the same call (flow) |
| A052 | a `let x: T` read, or left, before every path has assigned it (flow) |
| A053 | a `let x: T` assigned more than once, or inside a loop (flow) |
| A054 | `export` in a file that is not part of a package (edit: `pub`) (`[pkg.export]`) |
| A055 | a range whose bounds are not literals or constants of the base type, or not finite, ordered, or whole for `int` (`[settle.range-bounds]`) |
| A056 | a plain number where a ranged place is expected: needs `.clamped()` or a conversion (`[range.into]`, `[decide.range-literals]`) |
| A057 | `.clamped()` where the place has no range (`[settle.clamped]`) |
| A058 | `new` outside a builder field, a case's field or a parameter (`[settle.mod-words]`); not yet allowed in those places either |
| A059 | a module construct the checker does not check yet (`Name<T>` of a kind that carries no type): a stage 2 section that is not built |
| A060 | a `file` whose type cannot be decoded from the file, or does not match its path (`[settle.file-types]`, `[file.text]`) |
| A061 | a `file` path that leaves the package, or a glob that is not `<dir>/*.<ext>` (`[settle.file-paths]`) |
| A062 | a `name` declaration whose listed types or data source do not make a kind of name (`[settle.typed-list]`, `[dataname.kind]`, `[settle.data-entry]`) |
| A063 | a call in a builder chain that is no step of the builder (silent when the builder's file did not parse: `Sources::is_broken`), a chain not starting `<B>()`, or a builder field called `name` (`[settle.builder-start]`, `[settle.builder-names]`), or a union-list field called by its own name, whose tip names its cases (`[builder.union-list]`) |
| A064 | a step called more or less often than its field allows, or a required step never called (`[settle.required-missing]`); a workbench's `.show` and `.clock` are such steps (WORKBENCH.md's B005 and B006) |
| A065 | a name declared twice in a Program, or written other than as a bare identifier (`[name.once]`, `[arg.name-first]`) |
| A066 | a name no field of the Program declares, with the nearest (`[decide.did-you-mean]`) |
| A067 | a `language` block whose root, hooks or hook shapes do not fit (`[lang.*]`, `[settle.hook-shapes]`, `[settle.language-one]`, `[settle.problem-type]`, `[settle.state-record]`) |
| A075 | a data file that is not UTF-8 JSON or does not decode into its `file` declaration's type: a key missing that is neither optional nor defaulted, a key the type lacks, a wrong shape, a number out of range, an unknown enum member; the message names the file and the path (`$[1].price`) (`[file.missing]`, `src/modfile.rs`, `src/moddata.rs`) |
| A076 | a string a `name ... from` path reaches (or a glob's file name) that is no identifier, is a reserved word or appears twice, naming the file and where (`[settle.data-strings]`, `src/modname.rs`) |
| A077 | a frame, a unit or a tag that does not fit MODULES.md `[frame.*]`: a frame of other than 1, 2 or 3 axes, a unit measured in no unit of its module or in a loop, a tag on something but `f64`, `vec2`, `vec3` or `point<n>`, a unit or a rate tagging a point, a point of the wrong size, an unknown frame, a frame named like a unit it imports from `units` (by name or qualified: `<part>.frame.<frame>` has one spelling), a tag where no port carries it (with an edit that deletes it) |
| A078 | a package a host holds named `workbench`, `units`, `view` or `shade` with other text than the kit's (`[wb.kit-package]`) |
| A079 | a `language`, `builder`, `name`, `frame`, `file` or `export` in a workbench file (`[wb.several]`) |
| A080 | a write through a param's `.value` (`c.speed.value = 5`, `+=` too): the value is the host's; the tip says to read it into a local (`[param.id]`) |
| A081 | an event input with `max 0`, which could never queue an event (`[port.events]`) |
| A082 | a `Path<T>` place given what is no key path (a `Path<T>` parameter or local is one already and passes on, `[path.each]`): a computed value, a local that is not a builder value, a read through a union item, a tuple or a kit record, a whole param (`[path.roots]`, `[path.param]`) |
| A083 | a `Path<T>` kept in a top-level `let` or a Program's state (`[path.value]`) |
| A084 | the `ui` block or one of its entries is wrong: not `pub`, a second block, no `language` for its root builder, a word that is no entry (with the nearest; `action` says it is drafted and its body was not checked), no `view` package (the tip offers a bare `use view` and the edit), a view that is not `fn (st, p, v: View) -> Node` or `Box`, a panel with a frame, a view in a frame with no `frame <F>` entry, a frame entry that is a unit or not 2-D, a Step action whose work record has a field with no default (`[action.slices]`), a preview that names a size, which it no longer has (`preview <sample>()`: a cell size is `wb preview --size`; the parser keeps the old arguments so this finding can point at them) (`[ui.block]`, `[ui.view]`, `[ui.panel]`, `[ui.frame]`, `[ui.preview]`; the retired JS view module's W002, W008, W011) |
| A085 | a `control` that plays no Event input of `step`, with the nearest input (`[control.decl]`, `[ui.names]`; N013); a `step` list input whose elements are no record (a `union` Event) is named by its type, not its name |
| A086 | a `control` whose kind does not fit the record it plays: its input's (`.number` plays `{ value: f64 in <lo>...<hi> }` or `{ value: int in <lo>...<hi> }`) or its `to:` target's `Value<T>` (`.number` an `f64` or `int`, `.toggle` a `bool`, `.vector` a `vec2` or `vec3`, `.color` a `vec3`, `.choice` an enum, `.text` a `String`, `.pick` a name, `.points` a `[vec2 max <n>]`; the tip names the kind that fits the target), `.buttons` keys that do not number its fields, or `.triggers` with an unranged or wider-than-0...1 velocity or more keys than `count`; one rule, `kind_fits` in `src/modcontrol.rs` (`[control.kinds]`, `[control.record]`, `[control.to]`); also a `shows:` that reads a type other than the record's `value` (the tip names the state field type to point it at) and a Control with both `to:` and `shows:` (`[control.shows]`, `Cx::check_shows` in `src/ctor.rs`: the view package's `shows: ((S) -> T)?`, `S` the state `init` makes, fixed by `CasePlace::state`; a body that is no field path on the state is A082) |
| A087, A088 | retired (B7gMem, 2026-12-07): a Control's `to:` is typed `((B) -> Path<T>)?` in the view package, so a wrong lambda is the ordinary A011 or A007, a computed body A082, and a target the kind does not play A086 |
| A089 | a record that declares a type parameter: only functions are generic, the kit `view` package's `Value<T>` aside (`[gen.functions-only]`) |
| A091 | two params a run would hold under one name (`[param.id]`): every top-level `let` of every file the Program reaches is a param a run holds by name (`wb-run`'s `params_of`), so a package module's private `let <name> = param(…)` beside the entry's own, or any two `let`s of one name, is refused with one error naming both files and lines; the tip says to rename one (`src/modparams.rs`) |
| A092 | a `persist` or `keep` field that is not one of the state record's own fields: on another record, or inside a record the state holds (`[host.persist]`, `[host.keep]`, bench/HOST.md; `src/persist.rs`) |
| A093 | a `persist` field whose type holds a `Blob`, a function or a `Node` (`[host.persist]`) |
| A094 | a field marked both `persist` or `keep` and `out`, or both `persist` and `keep` (`[host.persist]`, `[host.keep]`) |
| A095 | a `WallTime` parameter of `step` that is `inout`, or a second one (`[host.date]`) |
| A096 | a `.file` Control with `to:` or `shows:`, or whose input is not `[File max <n>]` or `last <n>` (`[host.file-control]`; leaf `ksOMyy`) |
| A097 | a `pick` or `drop` gesture that names no `.file` Control (`[host.gestures]`; leaf `ksOMyy`) |
| A098 | a request pushed on an event output with no input of its outcome union, or two outputs of one request type, or two inputs of one outcome union (`[host.outcome-needed]`, `[host.outcome-port]`; `src/effect.rs`, `src/modports.rs`) |
| A099 | a request type taken as an input, or an outcome type given as an output, an event output or an `out` field (`[host.outcome-needed]`) |
| A100 | `Blob(...)`, `.(...)` for a `Blob`, or a `Blob` field written in code (`[host.blob]`; leaf `ksOMyy`) |
| A101 | a `persist` type with no bound (a list or map without `max`, a `Set`, `Bytes`, a type holding itself), or the bound is past `PERSIST_CAP` (64 KiB of JSON; a `String` counts 64 bytes) (`[host.persist-size]`) |
| B003 | a handle name the part lacks, or a handle of a workbench: a port, case, declared name, field or frame, with the nearest and the list (`[wb.handle-miss]`) |
| B004 | a value that is no part where `.part(...)` takes one (`[wb.part]`) |
| B020 | a Program `let` of a workbench file no `.part(...)` takes (`[wb.every-part]`) |
| S102 | a workbench handed to `.part(...)` (the composition's other S102 cases are `wb-workbench`'s) |
| S301 | a handle read outside the workbench's steps (`[wb.handle-use]`) |
| A074 | a step function (first parameter and result the builder) that reads a required field of it, which may not have been called yet (`[decide.partial-builder]`, `src/modpartial.rs`; a read through a helper it calls is the evaluator's `unset` trap) |
| A068 | a bare name that is a name of more than one of the kinds a union of names takes (`[settle.name-union-shape]`) |
| W001 | warning: an `inout` parameter the function never changes (edit, suggested) |
| W002 | warning: a private failing function whose every caller ignores the reason |
| W014 | warning: a statement `match` that only assigns one place or only returns (edit, safe) |
| W003 | warning: a `frame` entry of a `ui` block that no view draws in (`[ui.frame]`) |

## Tests

Integration tests are one binary, `tests/it/main.rs` (`cargo test -p bench-check --test it [<file name>]`; the file name filters by module). **To add a test file:** put it in `tests/it/`, add `mod <name>;` to `tests/it/main.rs`, and reach a helper folder (`tests/common/`, declared there with `#[path = "../common/mod.rs"]`) as `use crate::common;`, never `mod common;`. A file left loose in `tests/` still builds, as its own binary, but costs a link and runs serially: keep one there only if it needs its own process (a `#[global_allocator]` or process-wide state) and say why in its header. A test over about 2 s goes behind `#[ignore = "prerelease"]`.

`cargo test -p bench-check` (1257 tests, one of them this page's example; about 1.5 s, most of it `tests/it/fuzz.rs`).

| File | Holds |
|---|---|
| `tests/it/gpu_type.rs` | the `gpu` function type: a lambda or a function name flowing from a plain function type into a `gpu` place is recorded in `CheckedFile::gpu_sites` (a builder field, a union case field, a parameter), a `gpu` function goes where a plain one is wanted and records nothing, parameter and result types still match, and the type prints as `gpu (...) -> ...`; it names no rule id; `[decide.gpu]`'s `ok` and `bad` tests are bench-ir's `tests/it/decide_gpu.rs` (the subset check lowers, which this crate cannot ask), read by `coverage_modules.rs` by path |
| `tests/it/names.rs`, `numbers.rs`, `values.rs`, `calls.rs`, `quarry.rs` | one passing (`ok!`) and one refusing (`bad!`, with its code) test per typing rule, the rule id in the macro (`ok!(name, "num.no-mix", src)`); multi-file cases use `ok_files!`/`bad_files!` over an in-memory provider |
| `tests/it/coverage.rs` | reads LANGUAGE.md's ids and the tests' macros: every id is tested both ways or listed with the phase that owns it (parser, bench-eval, or no rule at all). **178 rules tested ok and bad; 56 ids belong to other phases** (234 ids, counting each `[str.fn.<name>]` and `[list.fn.<name>]` row) |
| `tests/it/flow.rs` | one `ok!` and one `bad!` per flow rule (narrowing and its forms and ends, returning blocks, definite assignment, must-mark, one place, capture, lifetime, pass-on); `bad!` tests assert the code, and the tests were seen to fail with the pass switched off |
| `tests/it/rulings.rs`, `review_probes.rs` | the main thread's rulings added after the checker landed, and the independent review's probes: the same `ok!`/`bad!` pairs, plus tests that the second try of a lambda leaves one set of locals |
| `tests/it/cascade.rs` | one finding per mistake: the legs' missing import, unlabeled lambda and refused call, each cut down; the import and label fixes applied |
| `tests/it/fixits.rs` | each fix-it applied to its source (`common::fixes`: apply the code's edits, check again, the code is gone and the program checks or exactly the named codes are left) |
| `tests/it/advice.rs` | one `quiet!` (no finding of any severity) and one `warns!` per warning, plus the cases that must stay quiet and how warnings sit with errors; `coverage.rs` counts them as the passing and refusing case of the advice rules |
| `tests/it/fix.rs` | `fix`: safe, suggested, a chain of passes, the pass bound, imported files, packages, the parser's edits |
| `tests/it/tree.rs` | the shape of the checked tree: every expression typed, locals numbered, patterns by field, make order, `short` links, imports to the declaring file, type arguments |
| `tests/it/corpus.rs` | the trial legs (below) |
| `tests/it/modules_numbers.rs`, `modules_parts.rs`, `modules_names.rs`, `modules_builders.rs`, `modules_language.rs` | stage 2 (MODULES.md): one `ok!`/`bad!` pair per rule built so far (ranges; module parts, packages, kit names, files; typed and data name kinds at the declaration; builder chains and arguments; the language block); packages use `ok_pkg!`/`bad_pkg!` over a manifest provider |
| `tests/it/coverage_views.rs`, `tests/it/views_paths.rs` | VIEWS.md's ids against those tests and bench-eval's `tests/views_paths.rs`, as `coverage_modules.rs` does for MODULES.md: `EXEMPT` (wb-ui, the render check) and `PENDING` (the checker's, not built: leaf `decls`). `views_paths.rs`: `Path<T>` as a type, in a place (a function's parameter, a typed `let`, a list item), and its refusals (`[path.*]`) |
| `tests/it/coverage_modules.rs` | MODULES.md's ids against those tests: each is tested both ways, `EXEMPT` (the parser or another phase owns it) or `PENDING` (not built yet; empty since 2026-12-07). **PENDING is the continuation list**: a rule leaves it in the change that gives it an `ok` and a `bad` test. Besides this crate's files it reads `bench-eval`'s `modules_build.rs`, `wb-run`'s `modules_run.rs` and `bench-ir`'s `decide_gpu.rs` by path |
| `tests/it/modules_values.rs`, `tests/it/modules_steps.rs` | the builder value (`value.*`, `settle.builder-equality`, `settle.optional-list`) and steps with logic (`step.*`, `settle.new-params`) |
| `tests/it/modules_case_max.rs`, `tests/it/modules_flow.rs`, `tests/it/modules_docs_pass.rs` | `[port.case-max]` with each refusal and the accepted form beside it; the flow rules inside every `language` hook (narrowing, definite assignment, `try`); what the dogfood legs had to guess, pinned as the checker behaves (a name from text in `init`, a derived `out` field omitted, a dot call needs a bare name, an empty typed cell is `none`) |
| `tests/it/modules_legs.rs` | the trial legs' module files (below) |
| `tests/it/modules_frames.rs` | MODULES.md "Frames": declarations, units, tags, where a tag may stand and its fix-it, erasure; each `[frame.*]` rule `ok!`/`bad!` |
| `tests/it/modules_workbench.rs`, `tests/fixtures/workbench/` | WORKBENCH.md's rules about a workbench file, each `ok_pkg!`/`bad_pkg!` (named in `coverage_modules.rs`, whose `WB_EXEMPT` lists the composition's and the run's rules): the designed camera, the survey and the typeset workbench files over the dogfood kits' packages (`scripts/bench-wb-dogfood/kits/`, read through `include_str!`) check with no finding of any severity, and a misspelled port, case, declared name, field or frame is refused with the nearest |
| `tests/it/fuzz.rs` | 4,000 character mutants of bench-syntax's own generator (`#[path]` to its `tests/common/mutate.rs`), 6,000 word mutants (a word of a program swapped for another: most still parse, and are ill-typed in a new way), 4,000 token soups, odd bytes; deep nesting of 13 shapes (the flow pass's too: narrowing tests, loops that change a place, `&&` chains, lambdas, `match`) and chains of 3,000 aliases and constants on a 1 MiB stack; a 400-record program |

The quarry (an unreviewed JS checker in a sibling worktree) was read for cases only: its test files were read, and each case was checked against LANGUAGE.md before it became a Rust test or was dropped (its code names are not kept; the `A` letter is). One case needed a decision the spec does not make: `sqrt(2)` and `min(1, 2.5)` check (its test accepted them; kept, and recorded as a decision below). Its `checked.d.ts` and `core-lib.js` shaped nothing here but the idea of a table of built-ins.

### The module legs

`tests/it/modules_legs.rs` runs the 33 module files under `legs/modules1` to `legs/modules7`. **13 the parser refuses, each with the rule the leg breaks (the table is in the test): limits after a type instead of inside the brackets (`[builder.list]`, `[builder.map]`, `[port.events]`), `name Col<T>` with no `in` list (`[typed.kind]`), fields with no commas (`[settle.parser-choices]`), `guard` as a name (a refused word), semicolons. The other 20 parse and none checks clean yet**: their Programs and builders need the second half of stage 2 (builder chains, Program names, `param`, `language`, ports), which is not built; the test asserts each is still refused and fails when one starts to check, so the first clean leg is noticed. A leg is a sketch, not an oracle: where it differs from MODULES.md the spec wins. Since the flow pass walks hook bodies, two corrected copies are refused too (`CHECKED_REFUSED`): `fm-haiku/fm.bench` (`describe` ends in a bare `match`, A050) and `langplay-haiku/langplay.bench` (`let a = st.analysis` after a `== none` test, A048).

### The corpus

`tests/it/corpus.rs` runs every `.bench` file under `scripts/bench-lang-trial/legs` except the module legs (28; those are `modules_legs.rs`) with the files beside it available to `use`. **6 parse cleanly; 5 check clean, 1 is refused with the rule it breaks; the other 22 the parser refuses** (semicolons, older forms; bench-syntax's tests own them).

After the flow pass the counts are the same: the five clean files stay clean (no narrowing, assignment, return or mark finding), and none of the six refusals is a checker bug; each is the rule named, and the one with two rewrites (round5 peg) checks clean with flow on.

| File | Outcome |
|---|---|
| round4/bench-sonnet/calc.bench | checks |
| round6 and round7, optics-haiku and optics-sonnet (4 files) | check (f64 arithmetic with literals in float places, `vec3`, records, lists, `let` assigned later) |
| round5/bench-haiku/peg.bench | refused: `A007` at lines 7 and 354 (`[decide.conversions]`: `Char(<n>)` gives `Char?`, so `String([Char(13)])` has no form). The `.ref(name)` arm binds: `[case.one-field-binder]` lets a one-field case bind its field under any name, so no `A037` stands here (tested, `corpus.rs`). With two one-line rewrites (`"\r"`, `Char(...) ?? ' '`) the whole file checks: the PEG runner's recursive union, its map of records and its strings are all typed (tested). The other PEG leg (round 5 sonnet) uses semicolons and does not parse. |

## Invariants

- **Never panics, never overflows a small stack.** The checker and the flow pass recurse on the tree, so nesting past the parser's own cap (150) is `A043`; alias chains and constant chains are depth-capped or iterative; imports nest to 64 files. Tested on a 1 MiB stack, in debug.
- **No `HashMap` where order is observable**: `OrderedMap` for everything iterated, `Vec` otherwise.
- **One mistake, one finding.** A refused expression has the `Error` type, which fits everywhere; the same finding made twice is kept once.
- **Diagnostics are `wb_base::Diagnostic`** with byte ranges in the file they are about.
- **No I/O.** The caller supplies text; the checker normalizes a relative path (`./`, `..`) but never opens one.
- **American English, zero crates.**

## Decisions the spec left open

Each is also reported to the integrator; a later ruling can overturn one.

- **A param's `in:` bounds take the param's own type, constants included** (`src/call.rs` `param_bound`). A top-level `let` types its param from its literals alone (`[settle.param-call]`), so `param(3, in: FLOOR...TOP)` with `int` constants is a `Param<f64>` and its bounds are refused (A007: "A param's bounds must match the param's type", with the `Param<int>` place as the edit). A `Param<int>` place (`let n: Param<int> = param(3, in: FLOOR...TOP)`) makes it an int param, so `int` constants are accepted; a float literal among the bounds still makes an `f64` param. Passed over: reading the constants' types in `decls.rs` to type the unannotated `let`, which would let a use of a constant settle a type.
- **`Path<T>` is a type (`TyKind::Path(T)`), and an expression becomes a path where a `Path<T>` place takes it** (`src/modpath.rs`, called from `coerce` and a call's argument). The expression is checked as the read it names, then recorded as `Res::Path` with the type `Path<T>`, `T` the read's own, its range included (`Path<f64 in 0...5>`); it goes where `Path<f64>` goes, since a path to a ranged place is a path to its base. Parentheses carry it. A map's lookup reads `T?` (the key may be absent); the path to it is `Path<T>`. A whole param is no path, `p.<param>.value` is. A path holds no write: its address is a string at run time (bench-eval), so bench-ir lowers `Path<T>` as `String`.
- **The `ui` block is checked as a `language` block's hooks are** (`src/modui.rs`, `src/modcontrol.rs`): each view, panel, frame extent and preview is an ordinary function sharing the block's locals, listed in `Checked::uis` (`UiInfo { decl, root, language, entries: Vec<UiEntryInfo { name, kind, index, sig, first_local, frame, control, target }> }`). A Control's kind is a case of the view package's `ControlKind`, checked as any case is: the entry is its place (`Cx::case_place`), which fixes the key-path case's `<B>` to the block's builder and, for a Control of an Event input, its `<T>` to the input's `value` (`ctor.rs` `make_key_path_case`; `[case.type-var]`); with `to:` the lambda's path fixes `<T>` (`sigcall.rs` `lambda_expr` reads a body in an open `Path<T>` result as a path). `check_ui` checks the Control entries before the views, so a Control with `to:` is `Control<Value<T>>` (`TyKind::RecordOf`, the one generic record, the view package's `Value<T>`), holds the path's type in `UiEntryInfo::target` and plays no Event input; `kind_fits` judges every Control's record once (`[control.kinds]`). A Control is a name of the package, typed `Control<R>` (`TyKind::Control`, `R` the record of the `step` input it plays, or `Value<T>`; `Res::Control`, at run time its name), entered in the file's scope beside the `let`s; a name near a Control's is offered in the unknown-name tip. `use view` is built in (`src/builtin.rs`) from `bench/packages/view`. `ui <B>` finds its `language <B>` in its own file or in the file that declares the builder it imports, so a Program's views may live beside the Program. A frame's entry and its views' names may be one name (`frame section`, `fn section`): a frame is looked up as a frame, never as a function. Only the `view` package may print a type parameter (`"{x}"`), which bench-eval makes the value itself, so a gesture keeps its record, value and target.
- **`Path<T>` in a top-level `let` or in `init`'s state record is A083** (`[path.value]`), found through lists, optionals, maps, tuples and the program's own records and unions. A port is a `step` parameter or `out` field of the state, so the state check covers it. A `Path` field of a kit record (the view package's `Move`, `Gesture`) is fine: it lives in one render.
- **`CheckedFile::text` keeps the checked text**, so a write-back can say the text changed under it (H012) without the host passing a hash; the spans of `parsed` and of a built Program's sites index it.

- **A constant declares its type** (`[lines.constants]` writes `let <NAME>: <T> = ...`), though the parser accepts none: `A034`.
- **A narrowable `T?` used as a `T` is accepted and listed**, not refused; only flow can say whether the test is there. A non-narrowable one (a call result) is refused here.
- **`let x: T` assigned later** is allowed (`late_init`); the exactly-once rule is flow's.
- **The `inout` marks are checked here**, as the call is resolved: `&` present where the parameter is `inout` and absent where it is not, a `&` argument naming a `var` place (`&m[k]` needs `default:`), and a call on a value passing it `inout` to your own function (`[inout.call-on-value]`). One-place overlap, lifetime and pass-on are flow's.
- **`fail` and `try` are checked against the function's failure type here** (`A014`, `A041`); a lambda with no expected function type, or passed to a pass-through core function, takes the failure type its body says. `try` on a call that cannot fail is refused.
- **A float literal among literals makes them `f64`** in a call as it does in a list (`[1, 2.5]`): `min(1, 2.5)`, `same(1, 2.5)`; a bare integer literal where only float overloads exist is a float: `sqrt(2)`, and as a receiver `4.sqrt()`; a literal receiver follows the plain call's first argument, so `5.min(2.5)` is `min(5, 2.5)` (`[decide.literal-operands]`).
- **A parameter and a `let` in the function's top scope clash** (`[fn.declaration]`: parameters are like `let`); a lambda's parameters are one scope with its block.
- **A function is passed and kept in a local, never stored or returned** (`[fn.lambda]`): refused when a function type is an element, field or optional payload, or a return type (`A032`).
- **A failing call in a constant or default is refused even when `match`ed** (`[settle.constant-order]`, `[decide.defaults]`: "may not call a failing function").
- **A unary `-` on an unsigned integer is allowed** (`[settle.int-edges]` makes it trap at run time).
- **`count` is a property only**, though `[list.fn]` lists it as a function row: `<xs>.count()` is `A018` (`[settle.properties]`).
- **Polymorphic recursion is found after all bodies are checked** (`src/recur.rs`): each call of one generic function of yours from another is kept with its type arguments, and a call whose argument is a type that holds a type parameter without being one (`[T]`, `(T, int)`) is refused when its callee leads back to its caller. Bare parameters in any order and concrete types make finitely many copies and pass; a call whose type arguments hold no type parameter starts over, so a cycle through one is finite (`f<T>` calls `g([x])`, `g` calls `f(1)`).
- **A named failing function in a pass-through call fails the call; in your own function's parameter it is an `A007`** (a lambda there is `A014`): the function types differ by `fails`.
- **An expression statement is a call, a `try` of one, or `fail(...)`**, parentheses allowed; an `if` or `match` is a statement, not an expression statement. A key counts as constant in a map literal when it is a number, string without `{}`, Char, `bool`, enum member (`.red`) or a named constant.
- **`Bytes` takes the list functions through the core table** (`min`, `max` have their own `Bytes` rows; the generic ones unify `[T]` with it); `==` treats `Bytes` as `[u8]` and ignores a list's `max`, nothing else does (`inout` stays invariant).
- **A package is one source**, named by `use <name>`, whose qualifier is the name's last segment; a package's own `use "<file>.bench"` is found relative to a folder named for the package (none).

- **Flow's reading of the spec** (each a ruling a later one can overturn):
  - **`let x: T` needs assigning on a path that reaches its block's end and before each read**, not on a path that `return`s first (`[var.let-var]`: "before it is read"); literal "every path" would refuse `let x: T; if c { return }; x = 1`.
  - **One place, one name applies to every call with an `inout` argument**, except that a core changing call's receiver may be read by its other arguments (`xs.push(xs.count)`, `[decide.changing-call-reads]`, the main thread's ruling at integration; the flow agent's literal reading refused it). `add(&xs, xs.count)` to your own function is refused. A list's element places overlap whatever their indexes; two map reads overlap unless both keys are different constants.
  - **`[inout.lifetime]`** constrains the place, not the value (`[decide.inout-copies]`, the main thread's ruling at integration, overturning the flow agent's refusal of `let c = p` and `return p`): a stored or returned value is a copy. What the rule refuses is a lambda assigning it (`A042`) and `inout` in a function type.
  - **`[inout.pass-on]`** is tested by passing on (ok) and by the two ways passing on goes wrong (twice in one call: `A051`; from a lambda: `A042`).
  - **`while` gives no narrowing after the loop** (`[decide.narrowing-forms]` names only the body).
  - **`a && b` false opens what both sides' falses open; `a || b` true what both trues open** (the sound intersection).
  - **Unreachable code is not checked** (after `return`, `break`, `continue`, a `fail(...)` statement, or a `match`/`if` whose paths all end): no `A048`, `A049`, `A050`-`A053` there.
  - **A change to a part keeps the narrowing of the whole** (`[decide.narrowing-parts]`); an assignment never narrows. **One `A048` per place** until a test opens it again.
  - **`try` goes on the call itself** (the typing's rule), so `risky().count` takes `(try risky()).count` as its edit.
  - **A narrowing of a constant** is never ended (a constant does not change). **A Program name** is as unchanging: a `!= none` test opens a read it keys ([absent.narrowing-places], the main thread's ruling of 2026-12-11), and nothing ends it ([name.once]: declared once, never assigned).

## Stage 2 (MODULES.md)

188 rule ids: see the line `coverage_modules` prints (`cargo test -p bench-check --test it coverage_modules -- --nocapture`); **pending**: none (`PENDING` in `tests/it/coverage_modules.rs` is the exact list).

**Built:**

- The parts of a module and the kit's types in the prelude (`Report`, `Level`, `Site`, `Clock`, `Time`, `Rng`; `Site` and `Rng` are plain records for now, not opaque).
- Packages: `pub` within a package, `export` beyond it; a manifest package's files are all loaded (`SourceProvider::package_paths`); `scope::exported(importer, target, name)` decides visibility; two files exporting one name are refused.
- Number ranges (`ranges.rs`, `TyKind::Range`): an expression's type is always its base, and the range it still has sits in `Cx::static_range`, which `coerce` reads. `.clamped()` and `<Alias>(<x>)` are `CallTarget::Clamp` and `RangeConvert`, which `bench-eval` runs (`tests/modules_ranges.rs` there).
- `file` declarations (`modfile.rs`) and `name` declarations (`modname.rs`: listed types, data sources). **Data files** (`[settle.data-checked]`): the loader asks the provider for each `file` declaration's bytes (`Sources::data`, `globs`), text files too; `modfile.rs` decodes a JSON file against its type with `moddata.rs`'s shape walk (a shape check that makes no value: a file's maps are JSON objects) and keeps the JSON in `Checked::data_files` (a text file's text as `Value::String` there; a glob's paths in `data_globs`, its files' values by name in `data_glob_files`, only when every match was served; the `file` behind each data name kind in `data_sources`); `modname.rs` reads the names (`Checked::data_names`), refuses bad strings (A076), and `<Name>.<id>`, `.<id>` and a Program's bare name are checked against them (A066 with the nearest, `[dataname.typo]`). Nothing is read when the host holds no file. `bench-eval` turns these into the constants' values (`src/files.rs`).
- Builders (`modbuilder.rs`): a builder is a `Record` to the checker (its `DeclInfo::Record` holds the types a hook reads) and its steps are `Sema::builders`; forms built: once, optional, list with limits, names, `[new <Name>]`, map of a declared name, lambda, a nested builder. `chain.rs` checks a Program's whole chain where its outermost call is reached: labeled, one-field, tuple and single arguments, required and counted steps, names declared and read in one scope per Program (with the nearest name), `let p = <B>()...` with no type.
- The `language` block (`modlang.rs`): root, the six hooks (bodies checked like functions, shapes fixed), what needs what.

Only a top-level `pub let` of a language's root builder is a Program and declares names (`[settle.program-def]`), or any top-level `let` of one in a workbench file (a file that `use`s `"workbench"`, `[wb.part-let]`); elsewhere a `let` without `pub` declares none (A065).

**Built in session 51 (mod51b):** the pre-pass of a Program's chain (`chain.rs` `prescan_name_types`, `Cx::name_types`) gives a bare name the type its declaring field fixes wherever it is read (`[typed.declaring-field]`), so `r[units]` is an `f64?` before or after the declaring step; a case's `(n: new <Name><T>, f: (<P>) -> <T>?)` lambda declares by result; `param(1, in: 0...2)` as a `Param<f64>` field's argument is a `Param<f64>` (`call.rs` `param_call`, the field is the place); `out <port> = <path>` fields (`decls.rs` `resolve_out_paths`, `FieldSig.derived`: the field-index path; its slot kept filled by bench-rt's `Rec::refresh` when a record is made and after every write (bench-eval), so every reader sees it; never given, assigned, passed `inout` or set by `with`, `A072` for an unknown, optional, list or `out` step in the path); a `///` on a `Time` or `Rng` parameter is refused as no port's description (`[port.doc]`: `Param.doc` and `Field.doc` hold the text for the host); a problem case named like a kit code (`A012`) is refused (`[check.code]`, `modlang.rs`); `names.rs` `unexported` says `pub` when the importing file is in the same package.

**Built in session 52 (chk52b): one finding per mistake.** *(Ben ruled 2026-12-05: keep it coarse, one finding per mistake, as a compiler that does not bury a typo under follow-ons; a hidden second error costing one more run is the accepted price.)* `loose_args` (the arguments of a call that was already refused) drops what it finds, and a Program's chain that had one skips the `A066` of names no one declared (`Cx::names_poisoned`, `finish_names`): a missing import or an unlabeled step is one finding, not thirty. A constant whose chain starts at an undefined `<Name>()` is not also `A034` (`decls.rs` `unresolved_chain_root`); an unknown name another file exports is reported once per file, with the import's fix. A value written without its label goes to the first field nothing else takes (`ctor.rs` `effective_labels`), is checked against that field and is one `A012` naming it. `prescan_name_types` also runs in nested chains and, for a name a lambda's result declares, checks the lambda ahead and forgets the check (`chain.rs` `probe_result`, kept only when it checked clean), so a read before the declaring step has the type. `site(<path>)` walks only a path's indexes and its root in the flow pass (`flow/expr.rs` `site_path`), so a path may pass through an optional read.

[decide.partial-builder] (`modpartial.rs`) refuses only reads whose object is the step function's first parameter or a `let` of it, in functions a chain calls as steps (`Sema::step_fns`); an alias of an optional type (`type Maybe = String?`) makes a builder field optional; in a name-union place the bare name wins over a function or constant in scope.

**Not built** (so a fresh agent starts here; `tests/it/coverage_modules.rs` PENDING is the exact list, in MODULES.md order): nothing. `PENDING` is empty: `decide.gpu`, the last, left it when the GPU leaf closed (2026-12-07, its text final). The `gpu` word, the type and the recorded sites are built, the subset check is `bench_ir::check_gpu_slots`, see bench-ir's README. Build time is built in `bench-eval` (`Program::build`; its `tests/modules_build.rs` is one of this coverage test's files): a chain's start and steps are `Res::Chain` and `Res::Step`, `site` and `reads` are `CallTarget::Site` and `Reads`, `param(...)` is a `Make` of its `Param` record. Built in this half: `Param<f64>`/`Param<int>` (the core records `ParamF64`/`ParamInt`, shown as `Param<T>`) and `param(...)` (`call.rs`), `site` and `reads` with the build-only rule (`src/modcheck.rs`); ports (`src/modports.rs`: `A072`), the opaque kit types (`A073`, `Rng.next` in the core table) and the build-only rule for `site`/`reads` across hooks; names in Programs (`src/names.rs`: `Res::Name`, `[name.place]`, `[decide.name-vs-local]`, the plain read `IndexKind::MapKnown`), typed names (`TyKind::TypedName`, `NameValue`, `Entry`: the per-entry `<T>`), union-list fields and the cases that declare names (`FieldSig::declares`, `Res::NameCase` for a name of one of several kinds). A `[case.type-var]` case (`new <Name><T>` beside a `(<P>) -> <T>` field) fixes its `<T>` at the call as a typed map field does: `make_fields` hands the name and the lambda to `declare_by_result`, so the lambda's result type becomes the name's type (`src/ctor.rs` `type_var_lambda`).

**The `gpu` function type** (`TyKind::Func { gpu }`; `[decide.gpu]`). A `gpu (<P>) -> <R>` type is interned apart from the plain one so a place keeps what it declared, and `assignable` and `unify` ignore the flag: a `gpu` function goes where a plain one is wanted, and a plain function value goes into a `gpu` place. Where one does (`Cx::coerce` for a builder field, a case field, a `let` or a return; `unify_arg` for a call's argument) the value's expression is recorded as a `GpuSite { decl, expr }` in `CheckedFile::gpu_sites` (cleared with the rest on a lambda's second try), and what the value holds is checked after lowering by `bench_ir::check_gpu_slots`, since bench-ir depends on this crate. A value that is already `gpu` is not recorded again. The checker's own `A032` refuses a union that holds a function when a value of it is returned, with one exception: the `view` package's `Node` (its `surface` case holds a `gpu` function) is no holder (`holds_in` in `typeres.rs`, found by `modui::kit_decl`), so a view and its helpers build, return and pass nodes as they do any other; `tests/it/surface_node.rs` holds it and that every other union is still refused. What `[gpu.surface-value]` adds (no `Node` in the state, a port or a top-level `let`, no `==` on one) is not enforced yet.

## The workbench file side (stage 4)

**Built-in packages** (`builtin.rs`): `use workbench`, `use units`, `use view`, `use shade`, `use host` and `use png` load the kit's own text (`bench/packages/<name>/<name>.bench`, `include_str!`; `png` is the five files its manifest's `modules` lists, in that order, loaded as a manifest package is, each under its own path, the first standing for the package) before any package the provider holds; a held package of that name with other text (or, for `png`, other files) is A078, and one the host reports a finding for (a stale manifest hash, K006) still reports it. **Frames** (`frames.rs`): `resolve_frame_decl`, `resolve_tagged` (the erased type and the `FrameTag`), and `check_tag_places` (`[frame.tag-where]`: a tag stands on a port's type, a record a port carries, a state's `out` field or an alias). **Handles** (`handles.rs`): `Cx::handle_path` resolves `<part>.in/out/frame...` from the part's language (`language_ports` reads the `step` signature and the state's `out` fields, so it needs no finished check of the language, which `language_of_root` forces on demand), the Program's own declared names (`Sema::program_names`, filled where a chain's names are settled, the declaring `let` checked on demand), and its frames (the package's own, the ones its files import by name, and the exported frames of a file it imports qualified, such as `use units`, under their bare spelling); `coerce_handle` takes a part let for `Part`, and a bare part, handle or slider for the one case of a union that holds it (`Cell`, `Sink`), also item by item of a tuple; `check_every_part` is B020 and A079. **The kit's types**: `Part`, `In`, `Out`, `Frame`, `Field<T>`/`Field` and `Value` are `TyKind::Handle`, resolved by name where no declaration of yours takes it; `Field<T>` assigns to `Field`, anything assigns to `Value`. **The `Workbench` builder** is `bench/packages/workbench/workbench.bench`; `.rename` and `.set` are exported step functions of that package, found with no `use` (`step_function` also looks in the builder's own file for an `export fn`). **A port per declared name** (`modports.rs` `each_port`): `[<Name>: <T>]`, `[<Name>: <T>?]` and `[<Name>: [<Rec> max <n>]]` are checked as one port each, and a read `<port>[<n>]` of the `step` parameter never fails (`IndexKind::MapKnown`, `Cx::each_port_read`).

## Traps

- **A `ui` view says it names no `language` of this package** → the root builder in `ui <B>` must be the builder of a `language <B>` in the same file or in the file the builder is imported from; import the builder by name. (confirmed 2026-12-06)
- **`send(<input>, Rec(row: <n>))` is refused for an `int in` field with a computed `n`** → write `<n>.clamped()`, or convert; the checker does not follow a loop's range (`[gesture.send]`). (confirmed 2026-12-06)

- **A handle path gives a part's names "Did you mean" from the part alone, and a checked-on-demand `let` can cycle** → `part_names` and `language_of_root` call `check_decl` on the part's `let` and its language; a new on-demand check must not depend on the decl being checked. (confirmed 2026-12-06)
- **A `frame`, `@` tag or `point<n>` in a package parses but the tag is refused (A077)** → a tag stands only on a port's type, a record a port carries or an alias; write it there, or delete it. (confirmed 2026-12-06)
- **A finding inside the arguments of a refused call never shows** → `loose_args` drops what the arguments find, so a real mistake there waits until the call is fixed; test it in a call that resolves. (confirmed 2026-12-05)
- **`export` is refused in a file the checker reads as the entry** → only a manifest package's files (provider `package_paths`) and the files they `use` are in a package; the entry file and what only it reaches are not. Write `pub`, or give the file to a package. (confirmed 2026-12-04)
- **A ranged number is refused where its base is fine, or the other way** → expression types are decayed to the base at `Cx::expr`; a range lives only in declarations, locals, function types and `static_range`. A new place that compares types must call `types.decay`, and one that fits a value into a place must go through `coerce`. (confirmed 2026-12-04)

- **A builder field's typed names read as untyped, or a declaration depends on its place in the file** → a map `[<Name><f64>: V]` and a list `[new <Name><f64>]` read with the typed key (`modbuilder.rs`), and anything that looks at a `language`, a `file` or a record before its declaration must `resolve_decl` it first (`[mod.order]`; `names.rs` `is_root_builder`, `modname.rs`). (confirmed 2026-12-05)
- **A test that should be refused passes** → check that the source parses (`refuses` fails on an `E` code); a parser refusal is not a checker refusal. (confirmed 2026-12-04)
- **A rule shows up as uncovered in `tests/it/coverage.rs`** → it needs an `ok!` and a `bad!` carrying its id (an advice rule: `quiet!` and `warns!`), or an entry in `EXEMPT` naming the phase that owns it. rustfmt may spread a macro call over lines; the scanner reads text, not lines. (confirmed 2026-12-04)
- **A stack overflow in a debug test** → the flow pass has no guard of its own: it is bounded by the parser's depth cap (150, `A043` past it), so a recursion that can go deeper than the tree needs an explicit stack. (confirmed 2026-12-04)
- **`cargo test` takes seconds longer than expected** → the root `Cargo.toml` builds `bench-check` with `opt-level = 3` in dev, as for `bench-syntax`; keep it, the fuzz checks tens of thousands of programs. (confirmed 2026-12-04)
