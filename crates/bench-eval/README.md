# bench-eval: Bench's reference interpreter

A checked Bench program in, a value, a failure or a trap out. This is the oracle every later backend (IR lowering, wasm, C, GPU) is compared with, the evaluator the build stage will use for constants, and the first runtime the page slice runs. It walks the tree [bench-check](../bench-check/README.md) hands over (the parser's syntax tree and the checker's side tables, keyed by the syntax tree's ids); it re-derives nothing. The language is [kit/bench/LANGUAGE.md](../../kit/bench/LANGUAGE.md); its rule ids (`[settle.int-edges]`) name the tests. Math comes from `bench-math` (never std's transcendental methods), so a native build and a wasm build give the same bits. The values, traps, budget counters, core primitives and the two value encodings are not here: they are [bench-rt](../bench-rt/README.md)'s, shared with the IR interpreter. This crate is the tree walker: evaluation, statements, places and calls. No I/O, no crate beyond the workspace's, builds for `wasm32-unknown-unknown`.

```rust
use bench_check::check_source;
use bench_eval::{Budget, Outcome, Program, Val};

let checked = check_source("bench 1\nfn double(x: int) -> int {\n  return x * 2\n}\n");
let mut program = Program::new(&checked, Budget::default()).unwrap();
match program.call("double", vec![Val::Int(21)]) {
    Ok(Outcome::Value(v)) => assert_eq!(v.show(), "42"),
    other => panic!("{other:?}"),
}
```

## API

| Item | Does |
|---|---|
| `Program::new(&Checked, Budget)` | refuses a program that has findings (`RunError::NotChecked`); computes every top-level constant once, in `const_order`, before anything runs (a constant that traps stops it here) |
| `Program::call(name, args)`, `Engine::execute(name, args, budget)` | calls a function of the entry file; trailing parameters with a default may be left off; each call starts with the full budget; `Ok(Outcome::Value)`, `Ok(Outcome::Failed(<failure>))` or `Err(RunError::Trap(Trap))`. `execute` is bench-rt's `Engine` (a budget per call; the steps, peak depth and cells counted, trap or not) |
| `Program::build(&Checked, Budget)` | build time (MODULES.md "Build time and run time"): `Program::new` (every top-level `let` once, Program chains included), then each Program's `check` and `describe`. `Ok(Built { program, warnings })`, or `Err(BuildError::Run(_))` (a trap, at its place) or `Err(BuildError::Problems(_))` (every problem, when one is at `.error`): `[settle.build-errors]` |
| `Problem { program, code, level, message, tip, file, span }`, `Level` | one problem as `describe` says it: `code` is the case's name (`[check.code]`), `file`/`span` the report's `at` or the Program's `let` (`[check.no-site]`); with no `describe`, the message is the code and the level `.error` |
| `Program::programs()`, `program_value(name)` | the Programs (each top-level `pub let` of a `language`'s root builder, `[settle.program-def]`), in file order; a Program's builder value, what the hooks get as `p` |
| `Program::hook(name, args) -> HookRun { outcome, inouts }` | runs a hook (`init`, `step`, `text`, `clock`, `check`, `describe`) with the full budget; `inouts` is each `inout` parameter's final value, so a host keeps `step`'s state (`[time.run]`) |
| `Program::signature(name)`, `functions()` | parameters (name, `TyId`), return and failure types, how many are required; what a host needs to convert values |
| `Budget { steps, depth, cells }` | (bench-rt's) `Default` is `kit/ir`'s `DEFAULT_BUDGET`: 10,000,000 steps (loop passes and calls), 372 call depth, 10,000,000 cells (what values gain: items, entries, members, code points). `Budget::stack_bytes()` is the native stack that holds its whole depth |
| `Program::with_stack(&Checked, Budget, bytes)`, `run_on_stack(bytes, f)`, `default_stack_bytes`, `WASM_STACK_BYTES` | the call owns its stack (below), so `Program::new` is all a native host needs; a host that knows its stack (a wasm host linked with another size, a test that wants a small one) declares it with `with_stack`; `run_on_stack` runs any closure on a thread of a given size (a test of a deep value) |
| `Trap { kind, file, span, function }`, `TrapKind::code()` | `index`, `overflow`, `division-by-zero`, `conversion`, `capacity`, `negative-exponent`, `steps`, `depth`, `cells` |
| `Val`, `val_eq`, `same_value_zero`, `val_cmp` | run-time values (below); `==` is IEEE, keys and `contains` are SameValueZero |
| `json::{val_to_json, json_to_val}` | bench-rt's JSON form (maps as `[key, value]` pairs, a case as `{"<case>": {...}}`, `nan` and `inf` as strings; strict reading with a path in each error), with a field's default run by this interpreter. `val_to_json` is `Err` for a value nested deeper than JSON holds (`wb_base::json::MAX_DEPTH`, 256) |
| `fmt::{js_f64, js_f32, to_fixed, group_commas}` | bench-rt's, re-exported: `String(x)` and `toFixed` as JavaScript does them, with Bench's words (`inf`, `nan`) |

## How it works

**Values** (`bench-rt`'s `value.rs`). `Val` is 16 bytes: `Int(i64)` for every integer type (the checker's types say which one), `F64(f64)` for both float types (an `f32` is kept rounded to `f32`), `Str(Rc<String>)`, `List(Rc<Vec<Val>>)` (also `Bytes`, which is a list of `u8` values), maps and sets over `wb_base::OrderedMap` (insertion order, no `HashMap` iterated), records and union cases as `Rc<Rec>`, vectors as four `f64`s and a size (`Vec`), and `vec2f` to `vec4f` as `VecF`, the same shape with every component kept rounded to `f32`. An optional never nests, so `none` is `Val::None` and a present optional is its plain value. **Every value is copied on assignment by an `Rc` clone; a change makes the copy (`Rc::make_mut`)**, so `[values.copy]` holds and a copy costs nothing until one side changes.

**Build time** (`src/build.rs`, `src/chain.rs`, `src/site.rs`, `src/nametype.rs`). A chain runs where its `let` is computed: `Res::Chain` makes an empty builder value (each field empty, `none`, or its default, so a step function sees the chain so far, `[decide.partial-builder]`), then each `Res::Step` adds one item, taken from the call's arguments as the field's form says (`[builder.*]`: a record item by label with its defaults, a tuple by position, a case of a union-list field into the one list in program order, a map item under the name it declares, a nested chain as any value). A step function is an ordinary call on the chain so far. The chain is walked iteratively, so a long one costs no stack. A name is its identifier's text (`Res::Name`), and a bare name for a union of names the case its kind picks. `site(<path>)` follows the path's fields and indexes through builder values to the item's site; `reads(<f>, <Name>)` walks the function's body for names of that kind, each once, in the order written. A `<Name>.Value` written under an untyped name whose type is not the value's traps `name-type` (`[decide.value-write]`): the type each typed name carries is learned as the chain declares it.

**A builder value is a `Val::Record` with three hidden fields** (decided here, `[value.fields]`): the builder's own fields in declaration order, then the Program's name (`<p>.name`, `[value.name]`), the site of the whole chain, and a tuple of each field's item sites (an `Int` site id per item; a site is an index into the machine's table of spans, and a `Site` value is the kit's `Site` record holding it). A field read and `with` see it as any record, `Rc` sharing makes it frozen for free (`[time.frozen]`), and bench-rt needs no change. Passed over: a new `Val::Builder` variant holding the name and sites beside the fields, which is clearer to read but touches every exhaustive match on `Val` in bench-rt, bench-eval and bench-ir's interpreter (equality, hashing, `show`, JSON, drop), for a value the checker already types as a record. Revisit if lowering wants the hidden parts typed.

**Control flow is `Err`.** `Result<Val, Flow>`: a trap, a failed call (`Flow::Fail`), `fail(...)` and `try` (`Flow::Raise`, the current function's own failure), `return`, `break`, `continue` all leave through `?`. A call boundary turns `Return` into the value and `Raise` into `Fail`; `match` on a failing call catches only `Fail`, so a `try` inside its subject still passes up, as `[fail.try]` says.

**`inout` moves the value out of its place for the call and back after it** (`src/place.rs`). The place's index and key expressions run once, when the place is resolved; the callee's final value goes back whether the call gave a value or a failure (`[inout.in-place]`, `[fail.undoes-nothing]`), and a list passed `inout` is never copied. A trap stores nothing: it ends the program.

**Lambdas** share their enclosing declaration's local numbering, and copy the locals they capture when they are made (`[decide.capture]`).

**No operation recurses on a value's depth** (`[guarantee.runs]`). A program can build a record chain millions deep inside its budgets, so dropping a `Val` (`impl Drop`), `==` and key equality, hashing and `show` all use an explicit stack (bench-rt's `value.rs`), and `==` and hashing visit each distinct shared node once, so a DAG that shares its children costs its nodes, not its paths (a doubling DAG 48 levels high compares in microseconds). `val_to_json` is bounded by JSON's own depth limit. Tested 2,000,000 deep on a 1 MiB thread (`tests/deep.rs`).

**The call owns its stack.** Call depth is the budget's, not the stack's: `Budget::stack_bytes()` is 1 MiB plus 128 KB a call level (about 48.5 MiB for the default 372), which covers the fattest shape the parser allows inside every call (`tests/stack.rs`: parenthesized sums, nested calls, `if`/`for`/`while`/`match` bodies, `if` expressions, `??`, record construction, a lambda in nested blocks; the worst took 81 KB a level, optimized). `Program::new` and each `call` or `execute` run the interpreter on a thread of `default_stack_bytes` (that size, up to `NATIVE_STACK_CAP`, 256 MiB, so a depth budget of a billion reserves no more), so a library caller on a 2 MiB test thread or a 64 KiB one gets a `depth` trap, never an overflow. Why a thread, and why `unsafe`: the program and its values are not `Send` (`Rc`), and the calling thread waits for the callee, so the move is a loan; it is one `unsafe impl Send` on a wrapper, in `src/lib.rs`, with the argument beside it. The spine (`eval`, `exec_block`) also reads its own stack pointer and traps `depth` once it has used what the host said it has: a backstop that never trips within a stack of the stated size, and turns an unoptimized build (about 6 times the frames) or a smaller declared stack into a `depth` trap instead of an overflow. Measured peak stack at the default depth, native: dev profile (bench-eval at opt-level 3) 29 MB, release 30 MB, bench-eval at opt-level 0 168 MB (which the backstop turns into early `depth` traps).

**wasm.** A wasm build is linked with a 24 MiB linear-memory stack (`.cargo/config.toml`, `-zstack-size=25165824` = `WASM_STACK_BYTES`; a test keeps them equal; the worst shape took 18 MB there, 48 KB a level) and `default_stack_bytes` assumes it (a host linked with another size says so with `Program::with_stack`), so the same backstop applies; wasm has no threads and runs the call in place. The binding limit in a browser is not that stack but the engine's own call stack (V8's is about 1 MB, not ours to size): at the default depth, only 2 to 4 levels of expression or statement nesting per call fit before the engine throws `RangeError`, and a wasm host must catch it, report `depth`, and drop the instance (the wasm stack pointer is not restored). See the leaf report; this needs a ruling.

## Decisions the spec left open

Each is also reported to the integrator; a later ruling can overturn one.

- **Trap names** (`[decide.trap-names]`): `index`, `overflow`, `division-by-zero`, `conversion`, `capacity`, `negative-exponent`, `steps`, `depth`, `cells`, and `name-type` (`[decide.value-write]`, MODULES.md Q1: a `<Name>.Value` written under a name of another type; named and reachable as a `TrapKind`, raised once typed names are built); nothing else is a trap.
- **Steps bound passes and calls, not work inside a primitive** (the IR design's "Known looseness"): `removeFirst` and a map `remove` are O(n), a `for` over a map and `+` on a shared list copy it, and none of that is charged. The cell budget bounds how big the inputs can grow, so the work per step is bounded too.
- **Budgets** (`[decide.budgets]`, proposed by the IR design pass): a step is a pass of a `for` or `while` body (charged as the pass begins, after a `while`'s test) and a call of a declared function or lambda (charged on entry, after its arguments and defaults are evaluated); a core function, even through a function value, is no step and no depth. A cell is one list or `Bytes` item, map entry, set member or string code point that an operation makes: an operation that makes a new collection or string charges everything new in it (`map`, `slice`, `chars`, `keys`, interpolation, `join`, `replace`, each piece of a `split`, `repeat`, `String(...)`); `+`, `+=`, `push`, `insert` and storing a new map key charge only what they add; literals, copies and assignment charge nothing. The count never goes down.
- **`any` and `all` stop at the first answer**; `find` and `findIndex` at the first match. The spec is silent; this is `Array.prototype`'s behavior.
- **`m[k, default: v]` evaluates `v` only when the key is missing**, as a read and as a place (`[decide.map-default-lazy]`, Ben 2026-12-04, replacing the eager rule of `[lines.eval-order]` for this one argument). A place resolves its default where `[decide.assign-order]` puts its key, before the assigned value; a trap, a failure or steps in `v` happen only when it runs.
- **`min`/`max` of an integer list compare as integers; of floats by `Math.min`'s rule** (`nan` wins, `-0` below `0`).
- **A `let` or `for` pattern's `_` takes its place in the checker's local numbering** (it has an id; the value is dropped).
- **A site stops at a record item** (`[settle.site-paths]` lets `site(<p>.<f>[<n>].<field>)` name a record item's field): the site is the item's whole call. A step's site runs from its `.` to its `)`; a field never called has the chain's site; a field called several times, its first call's.
- **`name-type` compares the value's run-time form** with the type the name carries: two integer types (`int` and `u8` in one kind's list) look alike at run time, so such a write does not trap. A name whose type the chain could not learn (a typed name declared by a step function's `new` parameter) never traps.
- **A param at build time is its starting value**: `param(<v>, in: ...)` is a `Param` record holding `v` (`[settle.param-call]`); the host-owned live value (`[param.id]`) is the host's, not built.
- **The kit records' defaults** (`Report`'s `level = .error`, `tip = none`) are read from the core table's tree: the checker does not check the core file's bodies.
- **`Program::call` finds functions in the entry file only**; a package's or imported file's function is reached through the entry file.
- **JSON** is bench-rt's (see its README): every map is an array of `[key, value]` pairs, a union case is `{"<case>": {...}}`, `nan` and `inf` are strings. `wb`'s `canonical` writer sorts an object's keys, so a record's fields print sorted, not in field order (the values are in order; only the text is not).
- **`{x:.n}` on an integer** converts to a float first (`toFixed` of the number); `{x:,}` on a float with no `.n` groups the shortest text's integer part. `n` is 0 to 100, as `toFixed`: the checker refuses a larger literal (`A019`) and the interpreter checks the cell budget against `n` before it formats.
- **Internal errors**: where the checked tree has a shape the interpreter does not run, the run ends with `RunError::Internal` (file and span), never a Bench trap and never a panic. `wb` reports it as a kit bug on stderr, exit 5. No program the type half accepts reaches it today (`3.f()` on a local function value is `A010`).

## Tests

`cargo test -p bench-eval` (about 200 tests, under a second).

| File | Holds |
|---|---|
| `tests/numbers.rs` | numbers: conversions, operators, integer and float edges, math (bit-compared with `bench-math`), `String(x)` and `toFixed` against known JavaScript outputs |
| `tests/vectors_f32.rs` | `vec2f` to `vec4f` (`[decide.vectors-f32]`): operators, functions and conversions, each rounded to `f32`; `[decide.inout-copies]` |
| `tests/strings.rs`, `tests/lists.rs` | every `[str.fn.*]` and `[list.fn.*]` row, maps, sets, bytes, vectors, the string and collection edge rules |
| `tests/flow.rs` | value semantics, evaluation order, short-circuit, `inout`, failure, `match`, loops, optionals, generics, captures, constants |
| `tests/budget.rs` | budgets and trap spans, the host API, a 1 MiB stack for deep recursion (plain, through lambdas and `match`, and fat expressions) |
| `tests/files.rs` | multi-file programs; that `push`, an `inout` list and element stores are not O(n) per call |
| `tests/json.rs` | each type through JSON, and the refusals |
| `tests/engine.rs` | `Engine::execute`: counts (also when trapped), a budget per call, the trap's function name, a call on a 64 KiB caller stack |
| `tests/ports.rs` | the three trial ports in `tests/ports/` (optics, PEG runner, calculator) against their JS originals' goldens in `tests/golden/ports-*.json` ([findings](../../project/2026-12-04-bench-ports-findings.md)); `ports-optics-native.json` pins Bench's own bits (rewrite with `WB_WRITE_GOLDEN=1`), for a later wasm run to check |
| `tests/deep.rs`, `tests/stack.rs` | values 2,000,000 deep on a 1 MiB thread; every nesting shape at the depth limit on `Budget::stack_bytes`, past it, on a small declared stack, and the wasm link stack kept in step (`WB_STACK_KB=<n> cargo test -p bench-eval --test stack measure -- --ignored --nocapture` measures) |
| `tests/modules_build.rs`, `tests/build_common/` | build time: builder values of every field form, nested chains, step functions, lets once, `check`/`describe` and the build errors, `init`/`step`/`text`, captures, `reads`, `name-type`. Its `ok!`/`bad!` marks count in bench-check's `tests/coverage_modules.rs` |
| `tests/coverage.rs` | reads LANGUAGE.md's ids and the tests' `rt!(name, "rule.id", ...)` marks: every id in `RUNTIME` (the ids `bench-check` exempts as "bench-eval", and the run-time sides of rules it tests by refusal) must have a test |

Programs in the tests check clean under the type half (`bench-check` today); once the flow pass lands they go through the full checker.

## Traps

- **A build test is `refused:` instead of the value you expected** → the checker refused the program; rerun it with `WB_SHOW_DIAG=1` to print the diagnostics. (confirmed 2026-12-05)
- **A new rule id has no run-time test** → `tests/coverage.rs` lists the ids it requires in `RUNTIME`; add a test marked with the id (`rt!(...)`) or, for a rule with no run-time side, leave it out. (confirmed 2026-12-04)
- **A test overflows the stack** → a `Program` call runs on its own thread, so it is a test of something else (a deep `Val` built or dropped on the test thread: use `bench_eval::run_on_stack`); a new recursion over the tree must go through `eval` or `exec_block` (they check the stack), a recursion over a value must be iterative; keep new helpers `#[inline(never)]`. (confirmed 2026-12-04)
- **A new nesting shape traps `depth` early in `tests/stack.rs`** → a frame grew: lower the frames (`#[inline(never)]`, box big locals) or raise `STACK_PER_CALL` in bench-rt's `src/trap.rs` and re-measure with the `measure` test. (confirmed 2026-12-04)
- **`Val` cannot be moved out of by a pattern** → it has a `Drop` (iterative); match on `&mut v` and `Rc::make_mut` or `std::mem::take`. (confirmed 2026-12-04)
- **A changing core function copies its list** → `core_call` must not clone the first argument: `Rc::make_mut` copies when anything else holds the list. (confirmed 2026-12-04)
- **A test of `\u{..}` in a Bench string fails to parse** → Bench has no `\u` escape; put the character itself in the source. (confirmed 2026-12-04)
