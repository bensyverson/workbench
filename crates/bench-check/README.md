# bench-check: Bench's type checker, first half

Bench source in; a checked tree and diagnostics out. This half does names, declarations and types: what every name means, what type every expression has, which function every call is. It does not do flow (narrowing, definite assignment, all-paths-return, `inout` overlap, must-mark for failing calls); that is `check-flow`'s, and it reads this crate's tree. The interpreter (`bench-eval`) reads it too. The language is [kit/bench/LANGUAGE.md](../../kit/bench/LANGUAGE.md); its rule ids (`[num.no-mix]`) name the tests. Built on `bench-syntax`'s arena tree and `wb-base`'s diagnostics; no I/O, no dependency beyond those two, builds for `wasm32-unknown-unknown`.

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
| `SourceProvider { file(path), package(name) }` | what the caller implements: text for a file path (already resolved against the importing file's folder, `[decide.file-imports]`) or a package name (one file per package); `MemorySources` is an in-memory one |
| `Checked { files, types, core_file, const_order, diagnostics }` | `ok()`, `codes()`, `file(id)`, `decl(DeclRef)`; file 0 is the entry, the core library is the last file |
| `CheckedFile { path, parsed, decls, bodies, exprs, patterns, stmts, narrow_uses }` | one file: its `bench_syntax::Parsed` and the side tables below; `expr(id)`, `ty(id)`, `pattern(id)`, `stmt(id)` |
| `FileDiagnostic { file, diagnostic }` | a `wb_base::Diagnostic` and its file; sorted by file, then start byte; the parser's findings are included |
| `Types`, `TyId`, `TyKind` | the interned types; `types.show(t)` writes one as source does |
| `visit::{Visitor, walk_file}` | every expression, pattern, statement and declaration reachable from a file's root, in source order (ids cannot be made outside `bench-syntax`, so a reader finds them by walking) |
| `codes::CODES`, `codes::registry()`, `codes::NUM_MIX` ... | the codes (below) |

## The checked tree

**Side tables keyed by the syntax tree's own ids, not a second tree.** Each file keeps its `Parsed` (arena, spans, doc comments) and the checker fills `exprs: Vec<Option<ExprInfo>>` indexed by `ExprId::index()`, `patterns` by `PatternId`, `stmts` by `StmtId`. A reader walks the syntax tree it already knows and looks each node up. Why, against a parallel typed arena: one source of truth for spans and shape, so the interpreter and the flow pass cannot disagree with the parser about what a node is; no second set of node kinds to keep in step; the checked information stays small (`ExprInfo { ty, res, short }`). Ids are per file, so anything that crosses files is a `DeclRef { file, index }` (the declaration's place in `parsed.file.decls`).

| Table | Holds |
|---|---|
| `exprs[e] = ExprInfo { ty, res, short }` | the type where the expression stands (a literal already has its place's type), and `res`, what it resolved to; `short` marks a link of a `?.` chain (it gives `none` when the part before it did; its `ty` is optional) |
| `Res::Local(LocalId)`, `Const`, `Func`, `CoreFn` | a name's binding: a local of the declaration, a constant, a function used by name, a core function used by name |
| `Res::Call(CallInfo)` | a call: `target` (`Fn(DeclRef)`, `Core(DeclRef)`, `Value` (a function value: a parameter, a local, a lambda), `With`, `Convert(ty)`, `CharOf`, `StringFrom`, `BytesOf`, `SetOf`, `ListOf`, `Vector(n)`, `Unwrap`), `args` positional with the receiver of a call on a value first (`ufcs`), `type_args` for a generic call, and `fails`, what a failure of the call carries |
| `Res::Make`, `EnumMember`, `Field`, `TupleItem`, `Property`, `VecComponent`, `Index`, `Lambda`, `Match` | a record or union case made with labels (field index, expression, in written order), an enum member, a record field, a tuple item, a computed property (`count`, `first`, `chars` ...), a vector component, an index kind, a lambda (its parameter locals, return and failure types, captures), a `match` and what it matches |
| `Res::Qualifier`, `Ctor`, `Callee` | a callee or qualifier that is not a value: a file qualifier (`ty` is `Error`), a type name that is called (`ty` is what it makes), the callee of a call on a value (`ty` is the function's type) |
| `patterns[p]` | `Wildcard`, `Case { decl, index, binders: (field index, LocalId) }`, `EnumMember`, `Literal`, `Ok(binder)`, `Failed(binder)` |
| `stmts[s]` | `Let(locals)`, `For { locals, source }`, `Match(kind)` |
| `decls[i]` (parallel to `parsed.file.decls`) | `Fn(FnSig)`, `Record`, `Enum`, `Union`, `Alias { ty }`, `Const { ty }`; defaults are `ExprId`s in the declaring file |
| `bodies[i]` | the locals of declaration `i`: parameters, `let`s and `var`s, loop names, lambda parameters, pattern binders, numbered in declaration order, with `kind`, `ty`, `mutable`, `late_init` |

**Types** are interned (`TyId`: equal types, equal ids), nominal for records, enums and unions (`Record(DeclRef)` is the whole identity, so a type may contain itself), aliases resolved away (`[settle.aliases]`: an alias names the same type), `Param(n)` for a generic function's type parameters. `Never` is the type of `fail(...)`, `Unit` of a function that returns nothing, `Error` of an expression that already has a finding (it fits everywhere and stays silent, so one mistake is one finding).

### What the flow pass reads

Seams, each tested: nothing here is a stub that passes.

- `CheckedFile::narrow_uses`: expressions typed `T?` that are used as a `T` (a name, a field path or a map read of such, `[absent.narrowing-places]`). The typing accepts them; flow must prove each narrowed at that point and refuse the rest. A call result used as a `T` is refused here, with the tip to put it in a `let`.
- `LocalInfo::late_init`: a `let` with no value. Assigning it is allowed here; flow checks it is assigned exactly once on every path (`[settle.definite]`).
- `CallInfo::fails`: every call's failure type. Flow checks that a failing call is marked `try` or taken apart with `match` (`[fail.must-mark]`). This crate checks that `try` and `fail` sit in a function that fails with the same type.
- `LambdaInfo::captures`: the enclosing locals a lambda reads, for `[decide.capture]` and `[inout.one-place]`.
- `Res::Match(kind)` and `PatInfo`: which arms return, for `[rec.match-ends-function]`.
- Not here, left for flow: narrowing itself, all-paths-return, `[inout.one-place]` overlap, `[inout.lifetime]`, `[inout.pass-on]`.

## Names and the core

A file's names: its own declarations, what `use "<file>.bench" { a, b as c }` imports, and the qualifiers its `use`s give (`lib` for `use "lib.bench"`, the last path segment without `.bench`). A bare name means a local, else the file's own or imported declaration, else the core. Two sources giving one name is refused only when the name is used (`A004`); `<qualifier>.<name>` or `as` says which. `core.<name>` reaches the core past a shadow. A file with a parse error is not checked; its names still exist (as refused declarations), so a use of one elsewhere stays silent.

**The core is a typed table written as Bench declarations** (`src/core_table.rs`): empty-bodied `fn` signatures and three constants, parsed and resolved like any file as the last file of the program (`Checked::core_file`). A name may have several declarations: the core is overloaded by its first argument's type (`[decide.core-builtins]`), your code is not (`A003`). A call picks the first overload whose first parameter takes the first argument, checking the first argument that is not waiting for a place (a literal, `[]`, `none`, a lambda). What a signature cannot say is a list of names in the same file: `push` takes any number of items; `map`, `filter`, `flatMap`, `reduce`, `any`, `all`, `find`, `findIndex`, `sorted`, `List` and `unwrap` accept a lambda that fails and then fail with its failure type, all lambdas in a call with one type (`[decide.failing-lambdas]`). Constructors (`Set`, `Bytes`, `String`, `Char`, `vec2`, the number conversions, `List`), `unwrap` and `with` have typing rules of their own (`src/ctor.rs`, `src/sigcall.rs`).

**Generic calls are inferred in two phases** (`[decide.inference]`, `src/sigcall.rs`): the arguments that are not lambdas and not waiting for a place, left to right, unify with the parameter types; then the lambdas, whose parameter types are now known and whose bodies fix the rest; then what waited (a literal takes its parameter's type, `[]` and `none` the place's; float literals go first so `same(1, 2.5)` is `f64`); a type still unsettled is `A024`. A call's result place never settles a parameter.

## Codes

Letter `A` (the parser's are `E`; `J` is reserved). `codes::CODES` holds each with a title; every refusal has a message, and a tip where a fix is obvious. Two carry machine-applicable edits: a missing or stray `&` (`A013`) and a property called with parentheses (`A018`).

| Code | Meaning |
|---|---|
| A001 | a name that is not in scope (the tip names a qualifier that exports it) |
| A002 | an undeclared type name |
| A003 | two declarations of one name in a file (types, functions, constants share one namespace) |
| A004 | a name two of your sources give, used without saying which |
| A005 | a `use` of a file, package or name that is missing, or private |
| A006 | files that import each other in a cycle |
| A007 | a value of one type where another is expected |
| A008 | two number types in one operation |
| A009 | a literal that does not fit the type its place needs |
| A010 | no function of that name takes this first argument |
| A011 | the wrong number of arguments |
| A012 | a missing, repeated or unknown label (records, union cases, `with`; a function takes none) |
| A013 | an `inout` parameter passed without `&`, or `&` on a plain parameter (edits) |
| A014 | `fail` or `try` where the function cannot fail |
| A015 | `== none` on a value that is not optional |
| A016 | an optional of an optional |
| A017 | `<s>.length` |
| A018 | a property called with parentheses (edit) |
| A019 | `{...}` of a type it cannot print, or a format for a non-number |
| A020 | `<m>[<k>] += <v>` |
| A021 | a condition that is not `bool` |
| A022 | a `match` that leaves a case uncovered |
| A023 | a duplicate arm, or an arm after `_` |
| A024 | a generic call whose arguments do not settle its types |
| A025 | an operation on a type parameter that only allows moving and `==` |
| A026 | assignment to something that is not a `var` place |
| A027 | `for` over a set, a string or a non-collection |
| A028 | a list `max` that is not a literal or constant, or a longer list in a shorter place |
| A029 | an integer `**` with a negative literal exponent |
| A030 | an alias or a record that contains itself |
| A031 | a constant that depends on itself or calls a failing function |
| A032 | a generic or overloaded function used by name without a place, or a function stored or returned |
| A033 | a field, member or case the type does not have |
| A034 | an expression whose type the place does not give (`[]`, `none`, `.case`, an untyped lambda, a constant with no type) |
| A035 | `?.` or `??` on a value that is not optional |
| A036 | an operator on a type it does not take |
| A037 | a pattern that does not fit what is matched |
| A038 | a local declared twice in one scope |
| A039 | `break` or `continue` outside a loop |
| A040 | a declaration of a built-in type name or `core` |
| A041 | failure types that differ, or a failure type that is not an enum, union or record |
| A042 | a lambda assigning a variable from around it |
| A043 | nesting deeper than 150 |

## Tests

`cargo test -p bench-check` (630 tests, one of them this page's example; about 1.5 s, most of it `tests/fuzz.rs`).

| File | Holds |
|---|---|
| `tests/names.rs`, `numbers.rs`, `values.rs`, `calls.rs`, `quarry.rs` | one passing (`ok!`) and one refusing (`bad!`, with its code) test per typing rule, the rule id in the macro (`ok!(name, "num.no-mix", src)`); multi-file cases use `ok_files!`/`bad_files!` over an in-memory provider |
| `tests/coverage.rs` | reads LANGUAGE.md's ids and the tests' macros: every id is tested both ways or listed with the phase that owns it (parser, check-flow, bench-eval, or no rule at all). **145 rules tested ok and bad; 66 ids belong to other phases** (211 ids, counting each `[str.fn.<name>]` and `[list.fn.<name>]` row) |
| `tests/tree.rs` | the shape of the checked tree: every expression typed, locals numbered, patterns by field, make order, `short` links, imports to the declaring file, type arguments |
| `tests/corpus.rs` | the trial legs (below) |
| `tests/fuzz.rs` | 4,000 character mutants of bench-syntax's own generator (`#[path]` to its `tests/common/mutate.rs`), 6,000 word mutants (a word of a program swapped for another: most still parse, and are ill-typed in a new way), 4,000 token soups, odd bytes; deep nesting of 8 shapes and chains of 3,000 aliases and constants on a 1 MiB stack; a 400-record program |

The quarry (an unreviewed JS checker in a sibling worktree) was read for cases only: its test files were read, and each case was checked against LANGUAGE.md before it became a Rust test or was dropped (its code names are not kept; the `A` letter is). One case needed a decision the spec does not make: `sqrt(2)` and `min(1, 2.5)` check (its test accepted them; kept, and recorded as a decision below). Its `checked.d.ts` and `core-lib.js` shaped nothing here but the idea of a table of built-ins.

### The corpus

`tests/corpus.rs` runs every `.bench` file under `scripts/bench-lang-trial/legs` (61) with the files beside it available to `use`. **11 parse cleanly; 5 check clean, 6 are refused with the rule they break; the other 50 the parser refuses** (module syntax, semicolons, older forms; bench-syntax's tests own them).

| File | Outcome |
|---|---|
| round4/bench-sonnet/calc.bench | checks |
| round6 and round7, optics-haiku and optics-sonnet (4 files) | check (f64 arithmetic with literals in float places, `vec3`, records, lists, `let` assigned later) |
| round5/bench-haiku/peg.bench | refused: `A007` at lines 7 and 354 (`[decide.conversions]`: `Char(<n>)` gives `Char?`, so `String([Char(13)])` has no form) and `A037` at 244 with `A001` for each use of `name` (`[rec.pattern-binding]`: a pattern binds a field by name; the case is `ref(n: String)`, so `.ref(name)` binds nothing). With three one-line rewrites (`"\r"`, `.ref(n: name)`, `Char(...) ?? ' '`) the whole file checks: the PEG runner's recursive union, its map of records and its strings are all typed (tested). The other PEG leg (round 5 sonnet) uses semicolons and does not parse. |
| modules1 and modules2, `playground.bench` (4 files) | refused: they import a file written in stage-2 module syntax (`language`, `builder`: `E006`), so the names they import do not exist (`A005`, `A002`, `A001`), and `let lisp = ...` has no type (`A034`, `[lines.constants]`), or is built from itself (`A031`, `[settle.constant-order]`) |
| modules2/fm-haiku/graph.bench | refused: it imports types from `fm.bench`, which is stage-2 module syntax (`A005`, `A002`), so its lambdas have no types (`A034`) |

## Invariants

- **Never panics, never overflows a small stack.** The checker recurses on the tree, so nesting past the parser's own cap (150) is `A043`; alias chains and constant chains are depth-capped or iterative; imports nest to 64 files. Tested on a 1 MiB stack, in debug.
- **No `HashMap` where order is observable**: `OrderedMap` for everything iterated, `Vec` otherwise.
- **One mistake, one finding.** A refused expression has the `Error` type, which fits everywhere; the same finding made twice is kept once.
- **Diagnostics are `wb_base::Diagnostic`** with byte ranges in the file they are about.
- **No I/O.** The caller supplies text; the checker normalizes a relative path (`./`, `..`) but never opens one.
- **American English, zero crates.**

## Decisions the spec left open

Each is also reported to the integrator; a later ruling can overturn one.

- **A constant declares its type** (`[lines.constants]` writes `let <NAME>: <T> = ...`), though the parser accepts none: `A034`.
- **A narrowable `T?` used as a `T` is accepted and listed**, not refused; only flow can say whether the test is there. A non-narrowable one (a call result) is refused here.
- **`let x: T` assigned later** is allowed (`late_init`); the exactly-once rule is flow's.
- **The `inout` marks are checked here**, as the call is resolved: `&` present where the parameter is `inout` and absent where it is not, a `&` argument naming a `var` place (`&m[k]` needs `default:`), and a call on a value passing it `inout` to your own function (`[inout.call-on-value]`). One-place overlap, lifetime and pass-on are flow's.
- **`fail` and `try` are checked against the function's failure type here** (`A014`, `A041`); a lambda with no expected function type, or passed to a pass-through core function, takes the failure type its body says. `try` on a call that cannot fail is refused.
- **A float literal among literals makes them `f64`** in a call as it does in a list (`[1, 2.5]`): `min(1, 2.5)`, `same(1, 2.5)`; a bare integer literal where only float overloads exist is a float: `sqrt(2)`.
- **A parameter and a `let` in the function's top scope clash** (`[fn.declaration]`: parameters are like `let`); a lambda's parameters are one scope with its block.
- **A function is passed and kept in a local, never stored or returned** (`[fn.lambda]`): refused when a function type is an element, field or optional payload, or a return type (`A032`).
- **A failing call in a constant or default is refused even when `match`ed** (`[settle.constant-order]`, `[decide.defaults]`: "may not call a failing function").
- **A unary `-` on an unsigned integer is allowed** (`[settle.int-edges]` makes it trap at run time).
- **`count` is a property only**, though `[list.fn]` lists it as a function row: `<xs>.count()` is `A018` (`[settle.properties]`).
- **A package is one source**, named by `use "<name>"`, whose qualifier is the name's last segment; a package's own `use "<file>.bench"` is found relative to a folder named for the package (none).

## Traps

- **A test that should be refused passes** → check that the source parses (`refuses` fails on an `E` code); a parser refusal is not a checker refusal. (confirmed 2026-12-04)
- **A rule shows up as uncovered in `tests/coverage.rs`** → it needs an `ok!` and a `bad!` carrying its id, or an entry in `EXEMPT` naming the phase that owns it. rustfmt may spread a macro call over lines; the scanner reads text, not lines. (confirmed 2026-12-04)
- **A stack overflow in a debug test** → a new recursion over the tree needs the `Cx::nest` guard (`expr`, `stmt`) or an explicit stack. (confirmed 2026-12-04)
- **`cargo test` takes seconds longer than expected** → the root `Cargo.toml` builds `bench-check` with `opt-level = 3` in dev, as for `bench-syntax`; keep it, the fuzz checks tens of thousands of programs. (confirmed 2026-12-04)
