# bench-eval: Bench's reference interpreter

A checked Bench program in, a value, a failure or a trap out. This is the oracle every later backend (IR lowering, wasm, C, GPU) is compared with, the evaluator the build stage will use for constants, and the first runtime the page slice runs. It walks the tree [bench-check](../bench-check/README.md) hands over (the parser's syntax tree and the checker's side tables, keyed by the syntax tree's ids); it re-derives nothing. The language is [kit/bench/LANGUAGE.md](../../kit/bench/LANGUAGE.md); its rule ids (`[settle.int-edges]`) name the tests. Math comes from `bench-math` (never std's transcendental methods), so a native build and a wasm build give the same bits. No I/O, no crate beyond the workspace's four, builds for `wasm32-unknown-unknown`.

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
| `Program::call(name, args)` | calls a function of the entry file; trailing parameters with a default may be left off; each call starts with the full budget; `Ok(Outcome::Value)`, `Ok(Outcome::Failed(<failure>))` or `Err(RunError::Trap(Trap))` |
| `Program::signature(name)`, `functions()` | parameters (name, `TyId`), return and failure types, how many are required; what a host needs to convert values |
| `Budget { steps, depth, cells }` | `Default` is `kit/ir`'s `DEFAULT_BUDGET`: 10,000,000 steps (loop passes and calls), 372 call depth, 10,000,000 cells (what values gain: items, entries, members, code points) |
| `Trap { kind, file, span }`, `TrapKind::code()` | `index`, `overflow`, `division-by-zero`, `conversion`, `capacity`, `negative-exponent`, `steps`, `depth`, `cells` |
| `Val`, `val_eq`, `same_value_zero`, `val_cmp` | run-time values (below); `==` is IEEE, keys and `contains` are SameValueZero |
| `json::{val_to_json, json_to_val}` | a value to and from `wb_base::Value` by its static type (table in the module doc): how a host passes arguments in and reads a result out |
| `fmt::{js_f64, js_f32, to_fixed, group_commas}` | `String(x)` and `toFixed` as JavaScript does them, with Bench's words (`inf`, `nan`) |

## How it works

**Values** (`src/value.rs`). `Val` is 16 bytes: `Int(i64)` for every integer type (the checker's types say which one), `F64(f64)` for both float types (an `f32` is kept rounded to `f32`), `Str(Rc<String>)`, `List(Rc<Vec<Val>>)` (also `Bytes`, which is a list of `u8` values), maps and sets over `wb_base::OrderedMap` (insertion order, no `HashMap` iterated), records and union cases as `Rc<Rec>`, vectors as four `f64`s and a size. An optional never nests, so `none` is `Val::None` and a present optional is its plain value. **Every value is copied on assignment by an `Rc` clone; a change makes the copy (`Rc::make_mut`)**, so `[values.copy]` holds and a copy costs nothing until one side changes.

**Control flow is `Err`.** `Result<Val, Flow>`: a trap, a failed call (`Flow::Fail`), `fail(...)` and `try` (`Flow::Raise`, the current function's own failure), `return`, `break`, `continue` all leave through `?`. A call boundary turns `Return` into the value and `Raise` into `Fail`; `match` on a failing call catches only `Fail`, so a `try` inside its subject still passes up, as `[fail.try]` says.

**`inout` moves the value out of its place for the call and back after it** (`src/place.rs`). The place's index and key expressions run once, when the place is resolved; the callee's final value goes back whether the call gave a value or a failure (`[inout.in-place]`, `[fail.undoes-nothing]`), and a list passed `inout` is never copied. A trap stores nothing: it ends the program.

**Lambdas** share their enclosing declaration's local numbering, and copy the locals they capture when they are made (`[decide.capture]`).

**The native stack never overflows.** The spine of the evaluator (`eval`, `exec_block`) counts what is live (`NEST_CAP`, 2,500) and traps `depth` past it; the rest of the evaluator is out of line (`#[inline(never)]`) so a frame stays a few hundred bytes. With the default depth budget, simple recursion and recursion through `map` and `match` need about 700 KB, and expressions that nest deeply on every call trip the cap first. Tested on a 1 MiB thread.

## Decisions the spec left open

Each is also reported to the integrator; a later ruling can overturn one.

- **Trap names** (`[decide.trap-names]`): `index`, `overflow`, `division-by-zero`, `conversion`, `capacity`, `negative-exponent`, `steps`, `depth`, `cells`; nothing else is a trap.
- **Budgets** (`[decide.budgets]`, proposed by the IR design pass): a step is a pass of a `for` or `while` body (charged as the pass begins, after a `while`'s test) and a call of a declared function or lambda (charged on entry, after its arguments and defaults are evaluated); a core function, even through a function value, is no step and no depth. A cell is one list or `Bytes` item, map entry, set member or string code point that an operation makes: an operation that makes a new collection or string charges everything new in it (`map`, `slice`, `chars`, `keys`, interpolation, `join`, `replace`, each piece of a `split`, `repeat`, `String(...)`); `+`, `+=`, `push`, `insert` and storing a new map key charge only what they add; literals, copies and assignment charge nothing. The count never goes down.
- **`any` and `all` stop at the first answer**; `find` and `findIndex` at the first match. The spec is silent; this is `Array.prototype`'s behavior.
- **`m[k, default: v]` as a read evaluates `v` whether or not the key is there** (`[lines.eval-order]`: arguments left to right, all run).
- **`min`/`max` of an integer list compare as integers; of floats by `Math.min`'s rule** (`nan` wins, `-0` below `0`).
- **A `let` or `for` pattern's `_` takes its place in the checker's local numbering** (it has an id; the value is dropped).
- **`Program::call` finds functions in the entry file only**; a package's or imported file's function is reached through the entry file.
- **JSON** (in `json.rs`): a map with `String` keys is an object, any other map is an array of `[key, value]` pairs; a union case is `{"case": "<name>", ...}`; an `f32` result prints as its shortest decimal; `canonical` JSON (keys sorted) is the writer, so output bytes are stable.
- **`{x:.n}` on an integer** converts to a float first (`toFixed` of the number); `{x:,}` on a float with no `.n` groups the shortest text's integer part.
- **Internal errors**: where the checked tree has a shape the interpreter does not run, the run ends with `RunError::Internal` (file and span), never a Bench trap and never a panic. `wb` reports it as a kit bug on stderr, exit 5. No program the type half accepts reaches it today (`3.f()` on a local function value is `A010`).

## Tests

`cargo test -p bench-eval` (about 200 tests, under a second).

| File | Holds |
|---|---|
| `tests/numbers.rs` | numbers: conversions, operators, integer and float edges, math (bit-compared with `bench-math`), `String(x)` and `toFixed` against known JavaScript outputs |
| `tests/strings.rs`, `tests/lists.rs` | every `[str.fn.*]` and `[list.fn.*]` row, maps, sets, bytes, vectors, the string and collection edge rules |
| `tests/flow.rs` | value semantics, evaluation order, short-circuit, `inout`, failure, `match`, loops, optionals, generics, captures, constants |
| `tests/budget.rs` | budgets and trap spans, the host API, a 1 MiB stack for deep recursion (plain, through lambdas and `match`, and fat expressions) |
| `tests/files.rs` | multi-file programs; that `push`, an `inout` list and element stores are not O(n) per call |
| `tests/json.rs` | each type through JSON, and the refusals |
| `tests/ports.rs` | the three trial ports in `tests/ports/` (optics, PEG runner, calculator) against their JS originals' goldens in `tests/golden/ports-*.json` ([findings](../../project/2026-12-04-bench-ports-findings.md)); `ports-optics-native.json` pins Bench's own bits (rewrite with `WB_WRITE_GOLDEN=1`), for a later wasm run to check |
| `tests/coverage.rs` | reads LANGUAGE.md's ids and the tests' `rt!(name, "rule.id", ...)` marks: every id in `RUNTIME` (the ids `bench-check` exempts as "bench-eval", and the run-time sides of rules it tests by refusal) must have a test |

Programs in the tests check clean under the type half (`bench-check` today); once the flow pass lands they go through the full checker.

## Traps

- **A port recursing about 120 call levels, each a few expressions deep, traps `depth` with the depth budget unspent** → `NEST_CAP` (2,500 live expressions) ends it first; `tests/ports.rs` pins this for the calculator's runaway-recursion case. Needs a ruling. (confirmed 2026-12-04)
- **A new rule id has no run-time test** → `tests/coverage.rs` lists the ids it requires in `RUNTIME`; add a test marked with the id (`rt!(...)`) or, for a rule with no run-time side, leave it out. (confirmed 2026-12-04)
- **A debug test overflows the stack** → a new recursion over the tree must go through `eval` or `exec_block` (they count), or be iterative; keep new helpers `#[inline(never)]` so the spine's frames stay small. (confirmed 2026-12-04)
- **A changing core function copies its list** → `core_call` must not clone the first argument: `Rc::make_mut` copies when anything else holds the list. (confirmed 2026-12-04)
- **A test of `\u{..}` in a Bench string fails to parse** → Bench has no `\u` escape; put the character itself in the source. (confirmed 2026-12-04)
