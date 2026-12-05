# bench-ir: Bench's core IR

A typed, structured tree of statements and expressions over numbered locals, one function per monomorphic function, every type in one interned table. This crate holds the data (the type table and the nodes), a printer whose text goldens compare, and a verifier that is the safety net after every pass. Lowering from the checked tree (first order, below) is here, and so is the interpreter (`interp/`, below). The design is [the IR design](../../project/2026-12-04-bench-ir-design.md), "The type table" and "The nodes". No I/O, no crate beyond the workspace's, builds for `wasm32-unknown-unknown`. **There is no serialized form**: the IR lives in memory only.

```rust
use bench_ir::*;

let mut p = Program { files: vec!["t.bench".into()], ..Program::default() };
let i32_ = p.types.int(IntTy::I32);
let span = SrcSpan::new(0, 0, 1);

// fn twice(x: i32) -> i32 { return x + x }
let mut b = FuncBuilder::new("twice", i32_, span);
let x = b.param("x", i32_, ParamMode::Value);
let (l, r) = (b.expr(i32_, ExprKind::Local(x)), b.expr(i32_, ExprKind::Local(x)));
let sum = b.expr(i32_, ExprKind::Int { op: IntOp::Add, ity: IntTy::I32, a: l, b: Some(r) });
let ret = b.stmt(StmtKind::Return(Some(sum)));
b.body(vec![ret]);
p.funcs.push(b.finish());

assert!(verify(&p).is_empty());
println!("{}", print_program(&p));
```

## API

| Item | Does |
|---|---|
| `TypeTable`, `TypeId`, `Ty` | the interned table (`types.rs`): structural types are one entry each (`intern`, and `int`, `list`, `opt`, ... helpers); records, enums, unions and closure unions are nominal, declared first (`declare_record`, `declare_union`, `declare_closures`) and defined after (`define_record`, `define_cases`) so a type can name itself; `get`, `find`, `iter`, `show` |
| `IntTy`, `FloatTy`, `VecTy`, `Field`, `Case` | the parts of a type; `IntTy::{min, max, fits_in}` |
| `Program`, `Function`, `Constant`, `Value` | the whole program: table, constants (a typed `Value` each), functions, entry points and the file table the spans index. A function has its parameters (a local and a mode, `Value` or `Inout`), result, optional failure type, typed locals, `counted`, and three arenas |
| `ExprId`, `StmtId`, `BlockId`, `LocalId`, `FuncId`, `ConstId`, `Label` | indexes; every node names its children by index, so a tree is walked with an explicit stack and dropping a deep one cannot overflow |
| `Expr { ty, span, kind }`, `ExprKind` | the expression table of the design, one variant each; `ExprKind::children()` lists the child expressions in order |
| `Stmt { span, kind }`, `StmtKind` | the statement table: `Let Set Change Eval If Switch ForRange ForEach While Loop Break Continue Return Fail TryCall` |
| `Place`, `Step`, `Arg` | a local, a path (`Field`, `Item`, `Comp`, `Index(local)`, `Entry(key)`) and the span of the place as written (`Option`; `Place::at`), where a trap of its walk is reported; an index and a key are locals, never expressions; no place carries a default |
| `SrcSpan { file: FileId, range: wb_base::Span }` | a file and a byte range in its UTF-8 text |
| `FuncBuilder` | builds one function's arenas; checks nothing, so a test can build a program that breaks one rule |
| `print_program`, `print_program_with(&PrintOptions)` | the text the goldens compare (below) |
| `lower(&Checked, entries) -> Result<Program, LowerError>` | first-order lowering from bench-check's checked tree (below) |
| `verify(&Program) -> Vec<Finding>`, `verify_with(&Program, Option<&dyn PrimSigs>)` | the verifier; empty means it passed; `Finding { rule, func, node, message }`, `Rule::code()` |

## Invariants

- **A node has one parent.** Sharing a node or making a cycle is a finding (V601), so every walk is a tree walk. The verifier, the printer and the (later) interpreter use explicit stacks: no host recursion per nesting level.
- **Every expression has an exact type**, and a node is checked from its own fields and its children's declared types. A child's type is never re-derived.
- **`TryCall` is the only home of a failing call.** A `Call` of a function with a failure type stands nowhere else (V501); a `TryCall`'s call is such a `Call` (V502).
- **`Opt` never nests** (V101). **`Unit` is only a function's result** (V104).
- **`Retype` goes from `[T max n]` to `[T max m]` with `m >= n`, or to `[T]`** (V306). An equal max is allowed.
- **A local is bound at exactly one site** (V203) and is visible from its binding to the end of its block. A loop's counter or binding, a switch arm's binders and a `TryCall`'s `err` are scoped to their body block; `ok` is in scope in `on_ok`, and after the statement too when `on_fail` ends in `Return`, `Fail`, `Break` or `Continue`.
- **Every loop carries a label** unique in its function; `Break` and `Continue` name an enclosing one.
- **The interning is by structure for structural types and by declaration for nominal ones.** Each `declare_*` call is a new entry; lowering keeps its own map from (declaration, type arguments) to the id. Interning a `Vec`, `Bytes`, `Str` or `Map` also interns what reading an element gives (the scalar, `u8`, `Char`, the key and value tuple), because the verifier holds an immutable table and finds those ids by lookup.

## The printer

Deterministic text, one declaration per line, every literal as `<value>:<type>` (`5:u8`, `1.5:f32`, `"k":string`) and every built value that has no type in its head (`tuple`, `makeset`, `makemap`, `prim`) with its result type after the arguments (`makeset(1:i32, 2:i32):set<i32>`), so a golden sees a type change; spans as `@<file>:<start>..<end>` after each statement (after each expression with `PrintOptions { expr_spans: true }`):

```text
fn f1 risky(l0) -> i32 fails string counted
  local l0 x: i32 @0:0..1
  body {
    if cmp.lt(l0, 0) { @0:0..1
      fail "negative" @0:0..1
    }
    return l0 @0:0..1
  }
```

A bad id prints as `e?<n>`, `s?<n>`, `b?<n>` or `t?<n>`; a cycle ends in `...`. The printer never panics, so a finding can be shown beside the program that caused it.

## Lowering

`lower(&checked, &["main", ...])` makes the named non-generic functions of the entry file and everything they reach, one copy per type arguments (a generic `first<T>` becomes `first<i32>` and `first<string>`, each a function). It reads bench-check's side tables and re-derives nothing; the verifier is the caller's to run (every test does). A form it does not lower is a `LowerError { internal: false, .. }` naming the form; `internal: true` is a state the checked tree should never be in. Code: `src/lower/` (`mod.rs` driver, types and instances; `fx.rs` one body's state; `expr.rs`, `stmt.rs`, `place.rs`, `call.rs`).

What it decides, beyond the design doc:

- **An implicit `T` into a `T?` is a `Wrap`; a list into a wider max is a `Retype`; an expression flow proved present (`narrow_uses`) is an `Unwrap`.** Each node takes its expected type from where it stands (a parameter, a field, a local, a return).
- **Lazy forms are a `Select`, or an `If` that sets a result local when a lazy side needs statements** (`&&`, `||`, `??`, `if` and `match` expressions, `?.` links). The result local is a `Declare`: no value, set by every arm (the verifier's V205 checks it), so a type with no placeholder value (a union whose every case holds itself) still lowers.
- **A failing call is hoisted into a `TryCall` ahead of its expression** (`try` and `match .ok/.failed`), and each earlier operand that is not a literal is spilled into a local first, so the source's evaluation order holds.
- **A map `default:` is lazy** (`[decide.map-default-lazy]`) and a key expression of a place, so it runs before the path to the map is bounds-checked (`[decide.assign-order]`). A read is `select(isnone(get(m, k)), <default>, unwrap(..))`. A place through `m[k, default: d]` names a plain `Entry(k)`: lowering binds `miss = missing <path> key k` and `d = select(miss, wrap(<default>), none)` where the place is evaluated, and stores `if miss { m[k] = unwrap(d) }` where the operation runs (after the other arguments and the value, as bench-eval adds the key), so the compound store or the push that follows changes the entry in place and `d` is always set when the verifier reads it. `KeyMissing` never traps, and counts an unreachable path (an index out of range) as a missing key, as bench-eval's `key_present` does. A plain store `m[k] = v` is the same `Entry`: the store adds the key. The verifier does not know whether a key is present. A key that another argument adds between the test and the store is overwritten by the default (not seen yet).
- **A compound assignment to `m[k, default: d]` reads the default and adds the key at the store** (`select(miss, unwrap(d), read m[k])`), after the arithmetic, as bench-eval reads then stores, so an arithmetic trap adds and charges no key; the parents' defaults are stored before the read, as bench-eval's read adds them. A push or an `inout` argument through such a place stores the default first, as bench-eval's take does.
- **A compound assignment spills its value first** when the place has a path or the value contains a call, so the value runs before the old value is read and the index checked (`[decide.assign-order]`; `x += f(&x)` reads `x` after `f`).
- **A `match` arm with several patterns is several switch arms**, the body lowered once per pattern with its own locals.
- **Parameter and field defaults are lowered at each call or construction, in the declaring file and with the declaration's own locals** (a `match` binder in a default or constant is numbered in that body, not the caller's). A constant is one IR const holding the value bench-eval computes once when it builds the program (`bench_eval::Program::constant_value`), so a use charges nothing and cannot trap; when building the program traps (a constant that traps), no const has a value (`Constant::value` is `None`) and the initializers trap at run, as bench-eval's `Program::new` does. The core's `pi`, `inf` and `nan` are literals.
- **Core calls are `Prim` nodes named after the core function** (`count`, `contains`, `get` for a map read, `add` for string and list `+`, `show`, `format` (value, spec) and `concat` for interpolation, `Char`, `Set`, `Bytes`, `String.chars`, `vec3f`); the changing ones are `Change`. The names and signatures belong to the bench-rt table (a later leaf); until then the verifier checks a `Prim`'s arguments' scope and shape only.
- **A nominal type is named for its declaration**, with `@<file>` appended when another declaration took the name (V105 refuses two with one name). Bench has no generic types today; when it has, an instantiation is named with its arguments as written (`Box<i32>`).

**A `?.` call that fails or gives unit** runs as statements in the present arm of an `If`: a failing one is a `TryCall` there (`try o?.g()`), a unit one an `Eval` (`o?.log()`, whose `unit?` has no IR type). **A `let x: T` assigned later** is a `Declare`. Lowering has no placeholder values.

Not yet: a function value that is a function's result (`fn pick() -> (int) -> int`, refused: the checker refuses these in your own code too, A032); a function held in data (a builder's function field, a lambda in a union case, list or map) is not a gap: it is a closure union, see "Stage 2: a package's hooks". A core function held in data (`.curve(abs)`) is refused by name. An entry point that takes a function is refused (a host cannot pass one). Stage 2 calls (`.clamped()`, range conversions, `in:` bounds, `site`, `reads`) are refused. `vec3(v2, z)` is not a gap: the checker refuses a vector made from a vector, so lowering never sees one.

**A `while`** is `While { label, test, cond, body }`: a test that needs statements (`while try t(n)`) puts them in `test`, which runs each pass before `cond`; a pass is charged after `cond` is true, as bench-eval charges it. **A call inside a `?.` chain** runs on the opened receiver in an arm of the link's `select` or `if`. **`**` on floats** is `prim pow`, the primitive the core function `pow` is. **A store through an optional flow proved present** steps `Step::Unwrap` into its payload.

**Depth.** Lowering recurses on the host stack, one level per nested expression (and per record type holding a record type). The parser caps one tree at 150 levels, but a field default or constant is lowered inside the expression that uses it, so a chain of records each defaulting to the next is as deep as the chain is long. Rather than turning every construct inside out for an explicit stack, lowering keeps a stack budget (`lower_in(&checked, entries, stack_budget)`; `lower` passes `STACK_BUDGET`, 768 KiB below the entry call, read from the address of a local) and past it returns a `LowerError` that is not internal. A host with a small stack (a worker, a test thread) passes less than its stack, as bench-eval's hosts do (`Program::with_stack`). In wasm the binding limit is the JS engine's call stack (V8's is about 1 MB), which the guard cannot see: the page's `RangeError` catch is the stopgap, as the bench-eval README says for eval. An unoptimized build spends over ten thousand bytes a level, so it would refuse a chain of about 60 records; the workspace builds bench-ir at `opt-level = 3` in the dev profile too (the parity tests run the interpreter for seconds otherwise), which takes thousands.

## Derived fields, and map keys a place adds

- **A builder-typed top-level `let`** (`pub let p = B().t(1)`) is a constant of the builder's record type: of the three hidden parts bench-eval's value holds after the declared fields (the Program's name, the chain's site, the field sites) the name is kept as the record's last field (`$name`) and the other two are dropped when the value is converted, function-valued fields are omitted ("Stage 2", above), and the constant has no initializer function, since the chain is build-time only (`tests/builder_constants.rs`).
- **Arguments run as written.** A record made, or changed with `with`, with its fields written out of declaration order binds each argument to a local in written order before the value is built in declaration order (`[lines.eval-order]`).
- **A derived field is an ordinary stored field.** `out <port> = <a>.<b>` (`[port.out-path]`) holds the path's value in a slot, as bench-eval's `Rec::refresh` keeps it, so a record that is shown, compared, hashed or returned carries it and a read of it is a plain `Field`. Lowering (`lower/derived.rs`) keeps the slot equal: a record made (`make`, `with`) binds its fields to locals in evaluation order and the slot is the path read from them; after a `Set`, a `Change` or a call that takes the place `inout`, a `Set` per derived field of each record on the place, deepest first. For a failing call that takes a place `inout`, the `Set`s open both arms of its `TryCall`. These stores charge nothing (steps and depth are charged by calls, and the keys they walk exist). The IR has no node or rule of its own for it. `tests/derived_fields.rs`.
- **Map defaults of one place walk.** An `inout` argument's defaults are stored when that argument runs, before the later arguments (`args_in_order`), as bench-eval walks the place there; a core changing call (`push`) keeps `[decide.changing-call-reads]`. The keys one place walk adds are charged together: with two or more defaults in a place, `flush_inserts` brackets the stores with the `hold` and `settle` primitives: the stores that add keys are counted, not charged, and `settle` charges the count at the place's span. Each inner default's `missing` flag is tested again after the outer stores (an outer default may hold the key), and so is a compound store's own entry. Same effect as bench-eval's `charge(added)` after the walk, visible only when a budget runs out in it.

## Stage 2: a package's hooks

`lower_program(&checked, "<program>", &["init", "step", "text", ...])` lowers the hooks of a `language` block (an entry name is the first hook of that name, as `bench_eval::Program::hook` finds it, even where the entry file has a function of the same name; plain `lower` takes the function first) for one Program, a top-level `pub let` of the language's root builder. The IR has no `language` block: a hook is a function (`InstKey::hook`; its parameters are the block's locals from the hook's `first_local`, and the entry call is charged at `0..0` of the block's file, `Program::entry_files`). A step's event input is an ordinary parameter (a list of records or union cases); `step`'s `inout` state comes back through `Interp::inouts()` as `HookRun::inouts` does. The host calls a hook with `p` = `Interp::program_value()`, the Program's constant as the IR holds it (below), not bench-eval's value. `tests/parity_packages.rs` runs the four stage 2 dogfood legs' hooks on both engines.

Decisions (the first four were made before this leaf; the rest are its):

- **Builder values are build-time constants.** The IR record of a builder keeps its declared fields (a function-valued one is a closure union, below) and ends in a `$name` field holding the Program's name: that is how `p.name` (`[value.name]`) is read (`Field(p, last)`). The chain's site and the field sites are dropped; `site(..)` needs them and is refused (below). `with` and field reads map a declared index to its slot (`Lowerer::slots`).
- **A function held in data is a value of a closure union** (`lower/defun.rs`, `data_union`): one union per signature (`(f64) -> f64`, `(Cells) -> T?`), a case per lambda (or function used by name) that a constant holds, its captured values (those that are not functions) the case's fields. A builder's function field, a lambda in a union case, a list or a map, a nested builder's field and an optional function field are all this: the record has the field like any other and `p.<f>(..)` is the union's uncounted `apply`, which switches on the case and calls the counted lifted lambda, so counts equal bench-eval's, and the value is the right Program's (or nested value's) lambda whichever Program is lowered. The constant's value is converted where it is made (`value_of` makes the case, adding it the first time), so a Program's builder constant is made where a hook reads it (and for the Program named), not for every Program of the file. A local of function type bound from data (a pattern's binder, a loop's item, a `let`) is a `Dyn` shape of the union and passes on to the core's higher-order bodies as any function value does (`rows.filter(test)`). A lambda whose result differs from the signature's only by a typed name's value (`f64?` for `<Name>.Value?`) is wrapped in `apply`. A union no constant holds a lambda of (a hook lowered with no Program) has no case and an `apply` that cannot run. A lambda that captures a function value, and a core function, held in data are refused.
- **A param is a record holding its value** (`ParamF64`, `ParamInt`), a constant like any other; a Program's lambda reads `drive.value` as a field read.
- **A name is its text.** A name kind or typed name lowers to `string` and a number range to its base type; a bare name is a string literal; `String(<name>)` is the same string. `<Name>(<text>)` of a data kind (`name Lang from catalog.languages[].id`) is `contains` over a constant list of the kind's names; `<n>.entry` is a read of a constant map from each name to its entry (`lower/names.rs`). A kind a Program declares (`name Op`) has per-Program names bench-eval tracks at build; `Name(<text>)` and `.entry` of it are refused.
- **`site` and `reads` are build-time only.** They read the chain's sites and a lambda's source, which are in no IR value, so a `check` that calls them runs on bench-eval at build, as `Program::build` runs it; `describe` lowers and agrees. Options for putting them in the IR: (1) keep this (recommended: `check` and `describe` run once at build, before any IR consumer exists); (2) a build-time prim `site(<root>, <path>)` the interpreter answers from hidden parts kept in the value, which no compiled backend could lower; (3) keep the sites tuple as typed fields of every builder record.
- **A kit record's default** (`Report`'s `level = .error`, `tip = none`) is read from the core file's tree, as bench-eval reads it (the checker does not check the core file's bodies).
- **A typed name's value is one transparent union per kind** (`lower/namevalue.rs`): `<Name>.Value` and the per-entry `<T>` of `[<Name><T>: <T>]` lower to a union named `<Name>.Value` whose cases are the value forms in bench-rt's form-byte order (`$int` `$float` `$string` `$bool` `$char`, `types::NAME_VALUE_CASES`; the `$` keeps them from a source union), with one field each. **Transparent:** the interpreter holds the payload itself, as bench-eval's untagged value is, reads a case from the payload's form for a `switch` or `IsCase`, makes the case as the payload, and tells bench-rt's shared code the type is `NameValue(kind)`, so a value encodes, hashes, compares (`Cmp`, which the verifier allows on it), prints and is shown exactly as bench-eval's, and the parity tests compare directly, with no normalizer. A read where the checker knows the entry's type (`<m>[<c>]` with `<c>: <Name><f64>` is an `f64?`) unwraps the case (`Fx::nv_convert`, called from `expr` where the IR type is the union and the checker's is not): a switch whose other arms are the kit-bug `unwrap(none)`, under an optional an `If` so a missing key runs nothing. A store wraps (`coerce`). `[decide.value-write]`: a write `<m>[<c>] = <v>` with `<c>` untyped and `<v>` a `<Name>.Value` is preceded by the `nameType` primitive, which traps `name-type` when the value's form is not one the name carries for the lowered Program (a constant table from bench-eval's `Program::name_value_types`, built at lowering from the Program the hooks are lowered for; bench-eval picks the Program from the builder values a call is given, which for a hook is `p`). A kind that lists an enum, a narrower integer than `int` or `f32` is refused where its value type is first lowered (`check_name_forms`: no case holds it); a Program whose function builds the builder value (`fn mk(k) -> B`) lowers its lambdas too (`decl_holding` finds the function). **Still refused:** `.clamped()` and a range conversion, and `in:` bounds. `Time` and `Rng` have no lowering here; `wb-run` owns them.

The data legs (`data-sonnet`, `data-haiku`) lower and agree: every hook but `check` (which reads `site` and `reads`, build-time only on bench-eval by ruling) runs on both engines on scripted picks and under cut budgets (`tests/parity_packages.rs`). Their rows `[Col<T>: T]` hold `f64`, `String`, `bool` and `int` cells in one map, and their lambdas sit in union cases, lists and maps of the builder.

## Higher order: lambdas, the core's bodies, the fallback

No lowered program holds a function type: `Ty` has no such variant, and a function value exists only while lowering, as a **shape** (`src/lower/shape.rs`): what it calls (a lambda site with the type arguments of the copy it was made in, a function by name, a core function by name, or a closure union) plus the shapes of the function values it captured. Code: `shape.rs`, `fnval.rs` (reading, binding and calling a function value), `lift.rs` (lambda lifting), `hof.rs` (calls that take or make one), `defun.rs` (the fallback), `core_bodies.bench` and `core_bodies.rs`.

- **Lifting.** A lambda becomes a counted function whose parameters are its captured values (those that are not function values), then what each captured function value needs at run time, then its own parameters. A call of a function value is a direct `Call` of it (or a `Prim`, for a core function passed by name). `let f = <lambda>` copies the captured values into fresh locals at that line (`[decide.capture]`).
- **Specialization.** A function with a function parameter is copied per shape of what it is given, keyed by (function, type arguments, shapes), demand driven; the function parameter is replaced by the values its shape needs. Passing a parameter on carries the shape on. A copy's name shows its shapes (`twice[λ@0:96]`).
- **The fallback.** (The same union also holds a function held in data: Stage 2, above.) A copy asked for, down a chain of copies, by a copy of the same function with a shape *inside* the new one (`f(g)` calling `f((x) => g(x) + 1)`) would never end, as polymorphic recursion would not (`bench-check/src/recur.rs`). That parameter, and only it, becomes a closure union (`Ty::Closures`): a case per lambda shape that reaches it, holding what the shape needs, and an uncounted `apply` that switches on the case and calls the lifted lambda. The lifted lambda is counted, `apply` is not, so counts equal bench-eval's. A union that holds itself is `heap` for needs.
- **The core's higher-order functions are Bench** (`core_bodies.bench`, checked by bench-check as a file of its own and lowered like your code): `map filter flatMap reduce any all find findIndex sorted List unwrap` (`hof_<name>`; `unwrap` per arity and with `else:`). They are uncounted (`Function::core`), so the lambda is charged and their loops are not. A lambda that fails makes the copy fail with its failure: a call of a failing shape inside a body is a `TryCall` that passes it up. `sorted` is `[decide.sort]`'s top-down merge sort, each merge into a scratch list (O(n log n); `tests/review50_ho_probes.rs` counts `Interp::operations()`, never time). `splitBefore` and the `Bytes` `filter`/`sorted` have bodies too (`hof_splitBefore`, `hof_filter_bytes`, `hof_sorted_bytes`; `splitBefore` reads the characters through the uncharged `charsOf`/`joinChars`, since `s.chars` charges cells bench-rt's `splitBefore` does not). `tests/lower_hof.rs` compares each body's signature with its core-table entry. **A function value chosen at run time** (`let f = if c { g } else { h }`, a `match`) is a closure union of its own (`choice_fnval`), one per choice site and type arguments and shared by every copy of the function (`choice_unions`): each arm's value becomes a case. **A function parameter left to its default** reads the default (a lambda or a name) in the declaring file. A generic function used by name as a value is not a gap: the checker refuses it (A032).
- **A core body is opaque.** An uncounted `core` function has no source of its own: a trap inside it, and the step and depth charged for each lambda it calls, are reported at the user's call that entered it (the interpreter keeps that call's span in the frame). A push inside it charges no cells; the body calls `charge(n)` where bench-rt charges (`map`, `filter`, `flatMap` at the end with the result's length; `List`, `sorted` and the `Bytes` forms up front) and `reserve(n)` where bench-rt checks the budget before it builds a batch (`flatMap`), so counts equal bench-rt's at success and at a trap. `charge` and `reserve` (and `charsOf`, `joinChars`, `rawBytes`) are functions of `core_bodies.bench` with no use of their own: a call lowers to the `Prim` of that name. The rule is in [the IR design's Budgets](../../project/2026-12-04-bench-ir-design.md). A new body that pushes must call `charge` for what bench-rt charges, or its counts differ at a cells trap.
- **Constants are initializers.** `Program::inits` lists a function per constant in bench-eval's order; an engine runs them first under the run's budget (a constant that traps stops the program with no counts, as `bench_eval::Program::new` does), then resets its counts. `consts` keeps the values lowering computed for a backend that does not run them.

## Needs

`needs_of(&program, func) -> Vec<NeedAt>`, `refused(&needs, &granted)`. A `NeedAt { need, span, via }` is one of `f64 heap text loop recursion trap` with the span of its **first cause** and `via`, the callees it came through, nearest first. Summed through calls on the IR; a function in a call cycle gets `recursion` at the call that closes it (members of a cycle summed before it closes may miss each other's needs). `trap` is every operation that can trap (a trapping integer operation, an index read or store, a checked conversion, a changing call): no range pass proves one safe yet. The `gpu` slot check lowers one lambda and calls `needs_of` on its lifted function (`lambda ...`).

## The interpreter

`bench_ir::interp::Interp::new(&program)` (`.with_checked(&checked)` to name a trap's function as bench-eval does; `Interp::with_tracer(&program, tracer)` for the debugger) implements bench-rt's `Engine`: `execute(entry, args, budget)` gives the outcome and the counts. It is built on bench-rt: `Val`, the traps, `Meter`, and every core primitive (`CoreHost::core_call_named`, the code bench-eval's calls too). Code: `src/interp/` (`mod.rs` the loop, frames and calls; `expr.rs`, `stmt.rs`, `place.rs`, `prim.rs`; `convert.rs` literals and the type kinds; `trace.rs`).

- **No host recursion** (Ben, session 48). One loop pops a `Task` (run a statement, start or finish an expression, begin a loop pass) off a task stack; operands go on a value stack; a call pushes a `Frame` on a frame stack. `return`, `fail`, `break` and `continue` truncate the task stack. So the whole depth budget holds on a 256 KiB thread (or any stack, wasm included), and a budget of a hundred thousand calls is held by the heap (`tests/interp.rs`). Not heap-bound: a literal or constant nested past 512 levels is refused at `Interp::new` (its conversion recurses), and a function with `counted: false` has no depth charge.
- **Budgets as the design says.** A counted function charges a step and a depth level on entry, after its arguments, at the call's span (the entry call at file 0, span 0..0, as bench-eval does); a `ForRange`, `ForEach` or `Loop` pass charges as it begins, a `While` pass after its test is true, at the loop statement's span; cells come from bench-rt's charges and, for map keys a place adds, from the place walk. Counts are bench-eval's, run for run (`tests/interp_corpus.rs`).
- **Copy-on-write through borrows.** A place is resolved to a path once, then followed with `Rc::make_mut`; a `Change` and an `inout` argument move the value out of its place (a placeholder stays), change it unshared, and put it back, so `push` in a loop is linear. `Interp::copies()` counts the times a change copied a value another holder shared (the place walk and the receiver of a `Change`); the linear-push tests assert it is 0, not a timing ratio (`tests/interp.rs`, `tests/review50_interp_probes.rs`).
- **Hooks.** `Interp::inouts()` is the final value of each `inout` parameter of the last entry call, by position (`step`'s state; empty after a trap), and `Interp::program_value()` the Program's builder constant, the `p` of a program lowered with `lower_program`. A trap at the entry call itself (the step or depth budget gone) is reported at `0..0` of `Program::entry_files[entry]`.
- **Counting work no budget counts.** `Interp::operations()` is the tasks run so far, a core body's included (its loops charge nothing): a test of a core body's cost asserts on it (`sorted_is_not_quadratic_in_the_list_length`: four times the list, about five times the operations), never on a clock.
- **The trace hook.** `Tracer { const ENABLED, const EXPRS, fn node(&mut self, &Event) }`; `Event { func, node: NodeRef::Expr|Stmt, span, touched: &[(LocalId, Val)] }`. A simple statement reports after its effect with the local it set or changed, a control statement as it decides or begins a pass, an expression after it is computed with the local it read. The interpreter is generic over the tracer; `NoTrace` has `ENABLED = false`, so every hook is compiled out.
- **Never a panic.** A state the verifier would refuse (a bad id, an `Unwrap` of `none`, a `Switch` that matches nothing, a call of a missing function) ends the run with `RunError::Internal` at the node's span.
- **What it does not do.** An entry call may leave off trailing defaulted arguments: lowering gives each entry an uncounted function per defaulted parameter (`Program::entry_defaults`), run under the run's budget before the entry call is charged, as bench-eval's `call_fn` does; a `Change` of kind `Insert` or `Remove` on a list is internal (bench-check's core has no such function); `Bytes` pushes are a list of `u8` values (bench-check refuses them as changing calls today); a trap in a constant is reported when the initializers run (see Higher order).
- **A place's trap is at the place.** A trap of a place's walk (`xs[i] = v` out of range: `index`; a map key it adds: `cells`) is reported at the `Place`'s span, the place as written, as bench-eval reports it (inside a core body, still the call that entered it). A place with no span reports at the node that runs it.

## The verifier

A finding is a kit bug, never the author's: it is not a `Diagnostic`. It names the rule (code and name), the function, the node (`Node::Expr`, `Stmt`, `Block`, `Local`, `Type`, `Const`, `Entry` or `Function`) and a message for whoever works on the kit. `verify` never panics. A `Prim` node is checked for its arguments' scope and shape only, unless the caller passes a `PrimSigs` (the signature table lives in bench-rt) to `verify_with`.

| Code | Name | Refuses |
|---|---|---|
| V101 | nested-optional | `Opt(Opt(_))` in the table |
| V102 | bad-type-id | a type id outside the table, in an entry, a local, a signature or an expression; a structural entry naming itself or a later entry (a cycle through structure) |
| V103 | bad-vector | a vector of other than 2 to 4 components |
| V104 | unit-misused | `Unit` anywhere but a function's result: a local, a list item, a field, an optional's inner type, the failure type, an operand that is a unit call |
| V105 | duplicate-name | two nominal types (record, enum, union, closure union) that print under one name; lowering names an instantiation with its type arguments as written in Bench, `Box<i32>` |
| V201 | unknown-local | a local id outside the function |
| V202 | out-of-scope | a local used before its binding or after its block (a `While`'s test block locals reach its condition and body, and no further) |
| V203 | rebound | a local bound at two sites |
| V204 | bad-place | a place step that does not fit its type (a field past the last, a step into the wrong kind, a non-integer index local, a key of the wrong type; `Unwrap` steps into an optional only) |
| V205 | unset-local | a `Declare`d local read (as a value, through a place, or by a partial store) on a path that has not set the whole local: a set inside a loop body or one arm of an `if` or `switch` does not count after it, and an arm that ends the function or loop pass counts for nothing |
| V301 | type-mismatch | two types that must be equal are not: `Let`, `Set`, an operand, an argument, a condition, a field, an item, a constant |
| V302 | bad-operand | an operation on a type it does not take: `Cmp` on an unordered type, a bad `Convert`, `Cross` off `vec3`, an index into a non-list, `Wrap` into a non-optional |
| V303 | bad-arity | the wrong number of operands, arguments, fields or items, or a list literal over its max |
| V304 | bad-index | a field, item, component, case or member index out of range |
| V305 | bad-literal | a literal or constant whose value does not match its type (including an integer out of its width, or an `f32` vector component that is not an `f32`) |
| V306 | retype-not-wider | `Retype` to a narrower max, or from an unbounded list to a bounded one |
| V401 | non-exhaustive | a switch missing a case with no default; any switch on an integer, `Char` or string with no default |
| V402 | duplicate-arm | two arms with one pattern |
| V403 | bad-pattern | a pattern of the wrong kind or out of range; a union arm that does not bind each field of its case, with the field's type, in order |
| V404 | bad-label | a `Break` or `Continue` outside its loop; two loops with one label |
| V405 | bad-return | `Return` or `Fail` that does not fit the function's result or failure type |
| V501 | failing-call-outside-trycall | a call of a failing function anywhere but a `TryCall` |
| V502 | bad-trycall | a `TryCall` whose call is not a call of a failing function, or whose `ok` or `err` local has the wrong type |
| V601 | shared-node | a node with two parents, or a cycle |
| V602 | bad-id | an expression, statement, block, function or constant id outside its arena, including the ids in `Program::inits` |
| V603 | bad-span | a span in a file the program's table lacks |
| V604 | bad-entry | an entry point naming no function; an entry default that is not a no-parameter function returning its parameter's type, or that stands past the last parameter |

What the verifier does not check, on purpose: that a function returns on every path, that a narrowed optional is really `some` (`Unwrap` is trusted from flow), that a charge or step count survives an optimization (parity tests do), and a `Prim`'s signature without a `PrimSigs`.

## Tests

`cargo test -p bench-ir`.

| File | Holds |
|---|---|
| `tests/verify_rules.rs` | for each rule, a passing program and the same program with one change that breaks it; plus the rule table against this README |
| `tests/every_node.rs` | the hand-built program that uses every expression, statement and type kind (`tests/common/every.rs`): it verifies and its printed text is `tests/golden/every_node.txt` |
| `tests/verify_negatives.rs` | one more breaking test for each rule check that no `verify_rules` test exercised alone (found by deleting each check and watching for a red test) |
| `tests/lower.rs` | lowering: the constructs program against `tests/golden/lower_constructs.txt` (`BLESS_GOLDEN=1` rewrites it; `tests/every_node.rs` takes the same switch), one test per decision above, and every function of the three ports and of every corpus file that checks clean (93 lower and verify, 27 are lambda-bound, none is anything else) |
| `tests/lower_review49.rs` | probes from the second review (all fixed: the lowering decisions they pinned) and the tests of the follow-up leaves: `while` tests, lazy map defaults, `Declare` results, the depth budget, IR constants, `?.` calls, `pow`, stores through optionals |
| `tests/lower_hof.rs` | lambdas, specialization per shape, every higher-order core function through both engines, the signatures of the core bodies against the core table, failing lambdas, the closure-union fallback (counts equal bench-eval's), no function type in a lowered program, needs with spans and `via` |
| `tests/interp.rs`, `tests/interp_corpus.rs` | the interpreter: the full depth budget on a 256 KiB thread, a 200,000-deep expression, linear pushes, the trace hook, internal errors; then every program of bench-eval's tests (each `rt!` case under the default budget, and every other string literal that reads as a program, `budgets.rs` and the like, under `LITERAL_BUDGET`; 265 run, only stage 2 forms unlowered), cut one short on each budget (600+ traps), and every function of the ports and legs that takes inventable arguments (56), each against bench-eval's value, trap (kind, file, span, function) and counts (`tests/run_common/` holds the harness; `agree` is exact, the value compared by its debug form so a float agrees to the bit) |
| `tests/parity_ports.rs` | bench-eval's port tests (`../bench-eval/tests/ports_common/`, included by path) on an engine that runs both and fails on any difference: the optics port's 1,000 raw and 1,000 aimed rays bit for bit, the PEG runner, the calculator; the 2,000,000-character PEG run is prerelease |
| `tests/parity_gen.rs`, `tests/progen/` | the random-program sweep: seeded, type-directed programs (`progen`, its shape in its doc comment) through both engines under a small budget and each budget cut one short; 200 seeds in the fast suite, 5,000 prerelease. A program that does not check is the generator's bug |
| `tests/parity_seeds.rs` | the seeds the 5,000-seed sweep caught after session 51 (record arguments out of declaration order, a vector's hidden lane after `with`), each run as the sweep runs it, plus minimal programs |
| `tests/parity_packages.rs`, `tests/package_forms.rs`, `tests/package_closures.rs`, `tests/package_typed_names.rs`, `tests/package_name_type.rs`, `tests/package_common/` | the stage 2 dogfood legs (`scripts/bench-pkg-dogfood/legs/`) built by bench-eval and their hooks run on both engines on scripted events, at cut budgets too (all four legs: `init`, `step`, `text`, `clock`, `describe`; `check` reads `site` and is build-time only); small workbenches for a function field per Program, `p.name`, a param read in a Program's lambda; lambdas held in a union case, a map, a nested builder, an optional field and by name (`package_closures`); cells of several types read and stored (`package_typed_names`); the `name-type` trap (`package_name_type`) |
| `tests/builder_constants.rs` | a builder-typed `let` lowered as a constant |
| `tests/derived_fields.rs` | `out <port> = <path>` fields through both engines: made, written through every kind of place, `inout`, failing `inout` calls, changing calls, `with`, shown, compared, map keys, at cut budgets |
| `tests/review51b_probes.rs` | the fourth review's probes, including the two `inout`-default and key-charge orders (vYsBiJ) |
| `tests/parity_findings.rs` | a regression test per difference the parity work found ([findings](../../project/2026-12-05-bench-ir-parity-findings.md)) |
| `tests/review50_probes.rs` | probes from the third review (`?.` calls that fail or give unit, placeholders, the small-stack depth guard); all fixed |
| `tests/review_probes.rs` | probes from the first review; all fixed, each now a passing test (an open one is named `red_probe_*` and `#[ignore]`d) |
| `tests/types.rs` | interning, nominal and recursive types, `show`, integer ranges, and a 200,000-deep expression verified, printed and dropped on a test thread's stack |

The golden is read by hand when it changes: print it, check each line against the program in `tests/common/every.rs`, then replace the file.

## Reusing the table for bench-rt's encoders

bench-rt's binary and JSON forms read `bench_check::Checked` and its `TyId` table today. For the IR to reuse them, the encoders would take a small read-only trait instead of the concrete table: `kind(id) -> TypeShape` with the cases `Int(IntTy)`, `Float`, `Bool`, `Char`, `Str`, `Bytes`, `Vec`, `List { elem, max }`, `Map`, `Set`, `Tuple`, `Opt`, `Record { name, fields }`, `Enum { name, members }`, `Union { name, cases }`, and `name(id)`. `Ty` here maps one-to-one onto those (it has no aliases or generics to resolve; `Closures` is a `Union` for the encoder, `Unit` has no value). The one gap is that bench-check's table has `f32` as a float kind but no `vec2f` yet (leaf 5FwEX1); `Ty::Vec(VecTy { n, of })` already has it. Not built here.

## Traps

- **Lowering never ends on a recursion that passes on a run-time chosen function value** → keep `choice_union` keyed by site and type arguments; a fresh union per lowering made each copy's `Dyn(u)` a new shape, so each recursive call asked for a new copy. (confirmed 2026-12-05)

- **V105 `closures@..` twice** → a closure union is named by its site, then `#<n>` for the second and later at one site (`Ty::Closures.ord`); a new place that declares one goes through `declare_closures`, never a hand-built `Ty`. (confirmed 2026-12-05)
- **A core body's count differs from bench-eval only at a cells trap** → its pushes charge nothing; call `charge(n)` where bench-rt charges, then run the agree tests at every cut budget (`tests/lower_hof_rest.rs`). (confirmed 2026-12-05)
- **A `guard` function in `core_bodies.bench` does not check** → `guard` is a keyword; the budget-check primitive is `reserve`. (confirmed 2026-12-05)
