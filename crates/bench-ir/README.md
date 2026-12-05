# bench-ir: Bench's core IR

A typed, structured tree of statements and expressions over numbered locals, one function per monomorphic function, every type in one interned table. This crate holds the data (the type table and the nodes), a printer whose text goldens compare, and a verifier that is the safety net after every pass. Lowering from the checked tree and the interpreter are later leaves; this crate builds nothing from source. The design is [the IR design](../../project/2026-12-04-bench-ir-design.md), "The type table" and "The nodes". No I/O, no crate beyond the workspace's, builds for `wasm32-unknown-unknown`. **There is no serialized form**: the IR lives in memory only.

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
| `Place`, `Step`, `Arg` | a local and a path (`Field`, `Item`, `Comp`, `Index(local)`, `Entry { key, default }`); an index, key and default are locals, never expressions |
| `SrcSpan { file: FileId, range: wb_base::Span }` | a file and a byte range in its UTF-8 text |
| `FuncBuilder` | builds one function's arenas; checks nothing, so a test can build a program that breaks one rule |
| `print_program`, `print_program_with(&PrintOptions)` | the text the goldens compare (below) |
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

Deterministic text, one declaration per line, spans as `@<file>:<start>..<end>` after each statement (after each expression with `PrintOptions { expr_spans: true }`):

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

## The verifier

A finding is a kit bug, never the author's: it is not a `Diagnostic`. It names the rule (code and name), the function, the node (`Node::Expr`, `Stmt`, `Block`, `Local`, `Type`, `Const`, `Entry` or `Function`) and a message for whoever works on the kit. `verify` never panics. A `Prim` node is checked for its arguments' scope and shape only, unless the caller passes a `PrimSigs` (the signature table lives in bench-rt) to `verify_with`.

| Code | Name | Refuses |
|---|---|---|
| V101 | nested-optional | `Opt(Opt(_))` in the table |
| V102 | bad-type-id | a type id outside the table, in an entry, a local, a signature or an expression; a structural entry naming itself or a later entry (a cycle through structure) |
| V103 | bad-vector | a vector of other than 2 to 4 components |
| V104 | unit-misused | `Unit` anywhere but a function's result: a local, a list item, a field, an optional's inner type, the failure type, an operand that is a unit call |
| V201 | unknown-local | a local id outside the function |
| V202 | out-of-scope | a local used before its binding or after its block |
| V203 | rebound | a local bound at two sites |
| V204 | bad-place | a place step that does not fit its type (a field past the last, a step into the wrong kind, a non-integer index local, a key or default of the wrong type) |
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
| V602 | bad-id | an expression, statement, block, function or constant id outside its arena |
| V603 | bad-span | a span in a file the program's table lacks |
| V604 | bad-entry | an entry point naming no function |

What the verifier does not check, on purpose: that a function returns on every path, that a narrowed optional is really `some` (`Unwrap` is trusted from flow), that a charge or step count survives an optimization (parity tests do), and a `Prim`'s signature without a `PrimSigs`.

## Tests

`cargo test -p bench-ir`.

| File | Holds |
|---|---|
| `tests/verify_rules.rs` | for each rule, a passing program and the same program with one change that breaks it; plus the rule table against this README |
| `tests/every_node.rs` | the hand-built program that uses every expression, statement and type kind (`tests/common/every.rs`): it verifies and its printed text is `tests/golden/every_node.txt` |
| `tests/verify_negatives.rs` | one more breaking test for each rule check that no `verify_rules` test exercised alone (found by deleting each check and watching for a red test) |
| `tests/review_probes.rs` | probes from the first review: the fixed ones pass, each `red_probe_*` is an open finding, `#[ignore]`d until filed work lands |
| `tests/types.rs` | interning, nominal and recursive types, `show`, integer ranges, and a 200,000-deep expression verified, printed and dropped on a test thread's stack |

The golden is read by hand when it changes: print it, check each line against the program in `tests/common/every.rs`, then replace the file.

## Reusing the table for bench-rt's encoders

bench-rt's binary and JSON forms read `bench_check::Checked` and its `TyId` table today. For the IR to reuse them, the encoders would take a small read-only trait instead of the concrete table: `kind(id) -> TypeShape` with the cases `Int(IntTy)`, `Float`, `Bool`, `Char`, `Str`, `Bytes`, `Vec`, `List { elem, max }`, `Map`, `Set`, `Tuple`, `Opt`, `Record { name, fields }`, `Enum { name, members }`, `Union { name, cases }`, and `name(id)`. `Ty` here maps one-to-one onto those (it has no aliases or generics to resolve; `Closures` is a `Union` for the encoder, `Unit` has no value). The one gap is that bench-check's table has `f32` as a float kind but no `vec2f` yet (leaf 5FwEX1); `Ty::Vec(VecTy { n, of })` already has it. Not built here.

## Traps

None yet.
