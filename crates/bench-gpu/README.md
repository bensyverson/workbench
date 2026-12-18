# bench-gpu: the GPU path

A `gpu` function (a lifted lambda and what it calls) becomes a verified **GPU LIR**, then the text of a GLSL ES 3.00 fragment shader with a line map and a uniform table. The GPU does not share bench-lir's memory LIR: a shader has no heap, no traps, no budgets and no `f64` ([the bench-wasm design](../../project/2026-12-05-bench-wasm-design.md), section 2). The plan is [the bench-gpu plan](../../project/2026-12-07-bench-gpu-plan.md) (decisions 1, 3, 7, 8, 12); the retired JS lir module and the retired JS emit/glsl are the JS reference, ported by decision, not by code. This crate holds the LIR's data, the **lowering** from Bench IR, the **verifier** and the **GLSL emitter**. No I/O, no crate beyond the workspace's, builds for `wasm32-unknown-unknown` (the pre-commit hook's `cargo build --workspace --lib` wasm build already covers it). There is no serialized form.

```rust
use bench_gpu::*;

// `prog` is a bench_ir::Program; `lambda` is a lifted lambda's FuncId whose first `n` parameters
// are its captures and whose last is the pixel's vec2f.
let (module, glsl) = compile(&prog, Entry { func: lambda, captures: n })?;
print!("{}", glsl.source);          // #version 300 es ...
print!("{}", glsl.show_line_map()); // each line -> function and Bench span, prelude, or scaffold
for u in &glsl.uniforms { /* u.name, u.ty, u.offset, u.source */ }
```

## API

| Item | Does |
|---|---|
| `lower(&bench_ir::Program, Entry) -> Result<Module, Failure>` | lowers the entry (a lifted function, its first `captures` parameters uniforms, the rest the pixel's input: exactly one `vec2f`; it returns a `vec4f` or a `vec3f`) and every function it calls, callee first, then verifies. `Failure::Refused(Vec<NotLowered>)` is the author's to fix, all refusals found, not only the first; `Failure::KitBug(Vec<Finding>)` is a LIR invariant the lowering broke |
| `emit(&Module) -> Glsl`, `compile` | the shader text, one `LineOrigin` per line (`Source { func, span }`, `Prelude(name)`, `Scaffold`), and the uniform table; `Glsl::show_line_map`, `Glsl::origin(line)` (a driver's error log names a line) |
| `verify(&Module) -> Vec<Finding>` | the verifier, run on every lowering; `Rule::Y001`..`Y010` |
| `Module { uniforms, funcs }`, `Func`, `Var`, `Stmt`, `StmtKind`, `Expr`, `ExprKind`, `GType`, `Builtin`, `UnOp`, `BinOp` | the LIR (below) |
| `Uniform { name, leaf, ty, count, offset, source }`, `UniformSource::{Capture(i), Param(ConstId)}` | one row of the uniform table: the GLSL name (`u_<leaf>`), the Bench name, its type (a scalar, a vector or a struct: a record, list or the like is one GLSL uniform struct), `count` (always 1), the word offset into the flat array the host uploads (32-bit words: `f32` bits, `i32`/`u32` bits, a bool as 0 or 1; `Module::words`), and where the value comes from |
| `NotLowered { code, span, message, via }`, `Code` | a refusal: `R001`..`R008`, the Bench span, a message with the way out, and the callee chain nearest the entry first |
| `compare::{Figure, TOLERANCE, Reference, RefSet, ColorFrom, compare, lines_of, Report, Worst, Located}` | the parity comparison (the `parity` leaf, decisions 8 and 9): a GPU readback (RGBA32F per pixel, rows from the bottom, every param set in order) held to the interpreter's reference. The figure is `TOLERANCE` = 1e-3 per color component and alpha exactly 1; `Figure::overridden(x, reason)` is refused with no reason (blank counts as none) or a figure that is not positive and finite, and never loosens alpha. `compare` gives each set's worst difference and count over, the worst color component over every set (its set, pixel, component, want and got, and the `return` its color came from: `Located { func, span, lines }`, the Bench span and the GLSL lines `lines_of` finds through the line map, exact span first, else the lines whose span holds it), and the first alpha that was not 1. A NaN or infinite read is infinitely far. A readback of the wrong length is a `ShapeError`. `Report::show` writes it, pointing into Bench text through a closure for a file's name and text. The crate runs neither side: the host builds the `Reference` (wb-commands' `wb gpu` does, on the IR interpreter) and hands in the floats |
| `names::{safe_name, identifier_problem}` | legal, unique GLSL identifiers |
| `Module::{words_of, rows_of, uniform_rows, show, leaves}`, `Leaf { name, ty, offset }` | `words_of(ty)`: the 32-bit words a value takes (a list is its count and all `max` items, the unused ones zeros). `leaves(&Uniform)`: the numbers and vectors of a uniform, each with the name the host sets it by (`u_scene.count`, `u_scene.items[3].c`) and its word offset, in word order: `wb-ui`'s `table_rows` makes the page's table from them, and `wb-ui`'s `uniform_words` fills the words from a `Val` by `StructKind` |
| `StructDef { name, source, kind: StructKind, fields }`, `GType::{Struct, Array}`, `ArrayDef` | the aggregates: `Module::structs` (a struct listed after the structs it holds) and `arrays` (a list's `items`, the only place an array lives) |
| `MAX_UNIFORMS` | 224, the fragment uniform `vec4` rows GLSL ES 3.00 promises. The table's rows are counted as std140 lays them out (`Module::uniform_rows`: scalars and small vectors share a row, a `vec3` takes 16 bytes of alignment, a struct and each array element start on a row), plus `HOST_UNIFORM_ROWS` (2) for the page's `wb_resolution` and `wb_frame`; past 224 is R008 |

## The LIR

Structured, typed **expression trees** (not three-address: GLSL compilers do their own SSA, and readable GLSL keeps the line map near the author's lines). Types: `f32`, `i32`, `u32`, `bool`, `vec2f` to `vec4f`, and structs and fixed arrays of them. Statements: `Let` (with no value, set before it is read), `Set` (a variable, one element of a list's items, a field path of a struct variable, or one vector component), `If`, `For var in start ..< end` over an `i32` or `u32`, `Break`, `Continue`, `Return`. Expressions: literals, variables, uniforms, `Unary`, `Binary`, lazy `Select`, `Convert` (`i32` or `u32` to `f32`), `Call(Builtin, ..)`, `Helper(index, ..)`, `Vector`, `Swizzle`, `Field`, `Index` (an array element), `MakeStruct`, `MakeArray`, `Zero`. Every node keeps its Bench `SrcSpan`.

**A node means what Bench means, not what GLSL means.** A shift count is masked to 31 (`[decide.shift]`), `pow` is Bench's `pow`, every float operation rounds to `f32`, `mix` is `a + (b - a) * t` with each operation rounded. Where GLSL leaves undefined what Bench defines, the emitter spells the node as a guarded function it writes (`wb_pow`, `wb_sqrt`, `wb_log`, `wb_atan2`, `wb_round_half_up`, `wb_round_half_away`, `wb_mix`, `wb_normalize`, and `& 31` on a shift count); the LIR carries no GLSL idiom, so a WGSL emitter can read it.

## Lowering

- **A capture is a uniform.** The entry's leading `captures` parameters become uniforms named for the parameter. A top-level `Param` read is a uniform too: `f32(<p>.value)` of a `Param<f64>` (the one `f64` a `gpu` function may hold, rounded at upload) and `<p>.value` of a `Param<int>` (an `i32`), named for the param's `let`, in the order they are first read. `f32(<k>)` of an `f64` literal or top-level `let` is rounded once, in the shader text. Any other `f64` is R001.
- **Math.** `abs floor ceil trunc sqrt exp log sin cos tan asin acos cbrt sign roundHalfUp roundHalfAway roundHalfEven atan2 pow hypot min max mix dot length normalize cross`; the driver's `sin`, `exp` and the rest are held to the kit's tolerance by the browser parity script, not to Bench's bits. An int `f32(<i>)` is one `Convert`.
- **Integers.** `+% -% *%`, `& | ^ ~`, `<< >>` and `min`/`max` on `i32` and `u32`; a trapping operation is refused (R007) with the wrapping spelling named unless `bench_ir::prove` (crates/bench-ir/src/proof.rs: intervals from literals, `.clamped()`, a mask, a loop counter, a conversion and a `let` bound once) shows it cannot trap: `+ - * -x abs` whose result fits, `/` and `%` by a nonzero literal (a `u32` dividend, or an `i32` one known 0 or more with a positive divisor: `DivI`, `RemI`), `int(<x>)` and `u32(<x>)` of a whole float or integer inside the type (`ToInt`),, a vector's `<v>[<k>]` with a literal `<k>`, and a list's `<xs>[<i>]` with `<i>` the counter of `for <i> in <a> ..< <xs>.count` (`<a>` 0 or more; neither `<xs>` nor `<i>` stored to or rebound anywhere in the function). `<x>.clamped()` is two selects (`nan` fails the first test, so it is `lo`).
- **`for`.** Only `for <i> in <a> ..< <b>` (Bench's ranges are `int`); `break` and `continue` leave the innermost loop only. The bound is evaluated once: the emitter hoists a bound that is not a literal or a uniform into `for (int i = a, wb_end1 = b; ...)`.
- **Names.** Variables and functions are made legal and unique (`float` becomes `float_`, `u_k` becomes `x_u_k`); `u_`, `wb_` and `gl_` are the emitter's.
- **Aggregates** (`src/lower/agg.rs`, leaf `Afl3jB`). A record and a tuple are structs of their fields. An enum is an `i32`. An optional is `{ some: bool, value: T }` (the payload's zero when none). A union (and a closure union that does not contain itself) is `{ tag: i32, <case>_<field>... }`, every case's fields present and the other cases' zeros. A list `[T max n]` is `{ count: i32, items: T[n] }`, the items past the count zeros. A store `xs[i] = v` (or `xs[i].f = v`) into a local list lowers when the index is the counter of `for <i> in 0 ..< <xs>.count`: the store changes an item only, so the count — the bound the counter stays under — never moves; a literal or a clamped index is not admitted, for the list may hold fewer items than its max. A read of a stored list stays R007 (the read proof requires the list stored to nowhere), so fold a stored list with `for <x> in <xs>`; an item cannot be updated in place from its own value (`xs[i] += 1.0` and `xs[i] = xs[i] + 1.0` are R007: they read an indexed item of a stored list), and a list rebound anywhere in the function, or stored through a counter other than its own loop's, is refused. The same proof is `Proven::store` in bench-ir, which `needs.rs` reads too, so `wb bench check` admits what the lowering admits. `for <x> in <xs>` is a counted loop over `0 ..< count` that binds `<x>` to the item; `match` is an `if` chain over the tag (arms that share a body are one test; the last arm, or the default, is the `else`); `<xs>.count` is the field. A list widened to a larger `max` is written item by item, so its source must be a variable. A top-level constant or literal of these types is inlined. A capture of these types is one uniform struct; the table flattens it to leaves. **Refused (R002):** a type that contains itself (a shader has no heap), a list with no `max` or a `max` of 0, a record with no fields, `==` and `!=` on a record, tuple, optional, union or list (compare the fields), a store into a list item behind a field, a `match` on a `Char` or string, a typed name's value. **R007:** a list index — a read's or a store's — the proof does not admit. Strings, maps, `u8`, `u16`, `i16` stay R002.
- **The pixel convention** is the emitter's `main`: `vec2 wb_uv = gl_FragCoord.xy / wb_resolution;`, the unit square, y up, sampled at the pixel center (GL's own, fields' and the retired JS harness's). The surface's frame (VIEWS.md `[gpu.pixel]`, the plan's option c) is another `main` of the same module, never another LIR: `emit_framed` / `compile_framed` write `vec2 wb_uv = wb_frame.xy + gl_FragCoord.xy / wb_resolution * wb_frame.zw;` with `uniform vec4 wb_frame;` beside the resolution (`FRAME`, `RESOLUTION`), so the host chooses the rectangle and which way y runs (a negative `dy` flips it). `wb_resolution` (a `vec2` uniform) and `wb_frame` are not in `Glsl::uniforms`: the host appends them to the table it sends (wb-ui's `surface` does, after the module's words). A `vec3f` result is written with alpha 1.

## Invariants (the verifier)

Run on every lowering; a finding is a kit bug, never the author's. Letter **Y**: every other letter has a family in `crates/`, `scripts/` or `project/` (W is VIEWS', R is lowering's), and Y had none (`grep -rhoE '\b[A-Z][0-9]{3}\b'`, 2026-12-06).

| Code | Guards |
|---|---|
| Y001 | a node's type disagrees with its operands or kind; an operator or builtin takes types it does not; a return of the wrong type; a loop whose counter and bounds are not one `i32` or `u32` |
| Y002 | a vector of a size outside 2 to 4; a component index past the vector |
| Y003 | a variable, uniform, helper, struct, array or field that does not exist; a helper called with the wrong number of arguments; a bare array outside a struct field |
| Y004 | a `let` or store whose value has another type than what it binds; a store to a loop's counter |
| Y005 | `break` or `continue` outside a loop |
| Y006 | a helper called before it is listed (callee first), a function that calls itself, or a struct that holds one listed after it |
| Y007 | an identifier not legal in GLSL ES 3.00 (keyword, built-in, `__`, an emitter prefix) or taken twice (a struct's or field's name too) |
| Y008 | a span that ends before it starts |
| Y009 | a function that can reach its end without returning |
| Y010 | a variable read outside the block that binds it, or bound at two sites |

## Refusal codes

R001 to R006 keep the retired JS lir module's numbers where its meaning carries over; R007 and up are new. A refusal carries the Bench span and, for a cause in a helper, the callee chain.

| Code | Means |
|---|---|
| R001 | an `f64` the shader depends on (a computed `f64`, an `f64` vector, a param's `value` read without `f32(...)`) |
| R002 | a value, type or statement with no form on the GPU (a string, a list with no `max`, a type that contains itself, `==` on an aggregate, `while`, `loop`, `inout`, a `break` out of an outer loop, a pixel input or result of the wrong shape, a `u8`, `u16` or `i16`) |
| R003 | a core function with no GLSL form (`trim`, `show`, ...) |
| R004 | recursion, or a call of a function the program does not hold |
| R005 | retired: the retired JS lir module's "a uniform the program does not declare"; captures are the uniforms now, so nothing emits it. The number stays taken |
| R006 | a float `%`: GLSL's `mod` floors and Bench truncates; write `x - n * floor(x / n)` |
| R007 | an operation that can trap (integer `+ - * / % ** abs`, `-x`, `int(<x>)`, a vector index, a range conversion), with nothing proving it cannot (`proof.rs`); the message spells the type as the source does (`int`, not `i32`), and a conversion's names floor, `.clamped()`, convert and `[gpu.whole]`; a range conversion's names `.clamped()` (the GPU cannot trap) |
| R009 | **not this crate's**: bench-ir's slot check (`check_gpu_slots`) refuses a function value it cannot follow to its definition (a local, a call's result, a generic function) or a lambda that captures a function, before this crate lowers it |
| R008 | the captures and params fill more than `MAX_UNIFORMS` (224) `vec4` rows once `HOST_UNIFORM_ROWS` (2: `wb_resolution` and `wb_frame`) are kept back. Rows are counted as std140 packs them (OpenGL ES 3.0 spec 2.12.6.4: scalar 4 bytes, `vec2` 8 aligned to 8, `vec3` 12 aligned to 16, `vec4` 16; a struct or array starts on a row and its size or element stride rounds up to a row), so small scalars share a row and a `{vec2f, f32, bool}` record is one row per item (`Module::uniform_rows`); the message names the largest and says to hold fewer or a smaller `max` |

## The pixel debugger's seam (leaf `cFDXXb`; the page's pane is the wb-core page leaf's)

The CPU form of a pixel is the IR interpreter's trace, the reference `compare` holds the GLSL to, not the test-only GPU-LIR interpreter (decision 11). `bench_gpu::trace` (re-exported at the crate root) is the call; it needs only what a `wb_ui::surface::Shader` already holds:

| Call | Does |
|---|---|
| `trace_pixel(prog, entry, captured, &input) -> Result<PixelTrace, String>` | runs the lifted function `entry.func` on `bench_ir::interp::Interp::with_tracer` with the shader's `captured()` values and one pixel's input (`Shader::program()`, `entry()`, `captured()`). `PixelTrace { steps, truncated, result }`: each `Step { func, node: NodeRef::Expr or Stmt, span: SrcSpan, locals: [(name, Val)], value: Option<Val> }` in run order (an expression's `value` is what it computed, a `return`'s what it gave, other statements show their local in `locals`); only the author's functions and lifted lambdas are steps (a core library body has no source of its own); `span.file` and `range` index the file table the program was built from (the page's own text for file 0). A different parameter count than `captured.len() + 1` is refused by function name. `trace_pixel_capped(.., cap)` keeps at most `cap` steps (`MAX_STEPS` = 20,000 by default) and sets `truncated`; `result` is the whole run's either way |
| `pixel_input(frame, size, i, j) -> [f32; 2]`, `pixel_val(input) -> Val` | the input of pixel `(i, j)`, `j` from the bottom: the shader's own `wb_frame.xy + gl_FragCoord.xy / wb_resolution * wb_frame.zw` in f32 (`frame` is `Canvas::frame`). The reference and the trace both call it, so they cannot drift |
| `color_of(&Val) -> Option<[f32; 4]>` | a trace's `result` as RGBA (a vec3f gets alpha 1) |
| `pixel_at(floats, size, i, j) -> Option<[f32; 4]>` | the GPU's value of the pixel out of a readback: `RGBA32F`, rows from the bottom, as `GPU_READ` answers (`web/gpu.js` `read` reads the whole framebuffer; there is no sub-rect read, so the page reads the node's grid and picks the pixel; None outside the grid or past a short read) |

The debugger shows `trace_pixel`'s steps beside `pixel_at` of the node's read and holds them to the figure the way `wb gpu --pixel` does (`Figure` per component, alpha exactly 1). The page reaches the shader's program and captures through the `Shader` its `Surfaces` built; nothing in this crate runs on a GPU. The pass-through that `wb gpu` names for a color's `return` is a sibling use of the same tracer (`wb-commands/src/gpu_reference.rs`).

## Integration notes (for the `word`, `surface` and `parity` leaves)

- **The `gpu` word's entry point.** `lower` takes a lifted function and its capture count; the lifted function of a lambda in a `gpu` slot is found by the `word` leaf's side table (`bench_ir::needs_of` runs on the same function first). Call `lower` with `captures` = the lambda's lifted capture parameters.
- **Filling uniforms.** For each `Uniform`: `Capture(i)` takes the `i`th captured value; `Param(c)` takes `value` of the top-level param held by constant `c` (`Program::params`), an `f64` rounded to `f32`, or an `int`. Write 32-bit words at `offset` (`GType::words`). `leaf` names it for a debugger.
- **A compile or link log** maps back through `Glsl::origin(line)`; since the LIR is verified it is a kit bug.
- **Size.** bench-gpu is linked into `wb-wasm` through `wb-ui`'s `surface` (leaf `mgp1Vd`): +53,455 bytes gzipped (2,034,481 to 2,087,936, +2.6%), recorded in `crates/wb-wasm/SIZE`.

## Tests

`cargo test -p bench-gpu` (one binary, `tests/it/main.rs`): the swirl pixel lambda lowered, verified and emitted against `tests/golden/` (text and line map) and held to the IR interpreter on a 16 by 16 grid over three param sets; generated scalar `int`, `u32` and `f32` programs (480 functions, a fixed seed); named programs for integers, floats, vectors and control flow; the guarded spellings' formulas against bench-math; a hand-built broken module per verifier code; a program that earns each R code; the `shade` package (`tests/it/shade.rs`: every export on bench-eval, the IR interpreter and the lowering, bit for bit over a seeded sweep, `ihash` against `tests/golden/ihash.json`, and `vnoise`/`fbm` through floor, clamp, convert: lowered, and held bit for bit like the rest); `tests/it/frame.rs`: the framed `main` beside the default one; `tests/it/compare.rs`: the parity comparison (the worst pixel and its located line, a difference at and past the figure, alpha, NaN, an override with and without a reason, the report's text). **The test-only GPU-LIR interpreter** (`tests/it/lir_interp.rs`) gives each node Bench's meaning (rounding to `f32` at each operation, the same bench-math) and is held bit for bit to `bench_ir::interp` (any NaN equals any NaN), so the wasm carries none of it. `BLESS=1 cargo test -p bench-gpu` rewrites the goldens; read the diff.

**Every code has a test that names it** (audit at the leaf `AB2Tus`, 2026-12-07; `grep -rlE 'Code::R00[0-9]|Rule::Y0[0-9]{2}' crates/bench-gpu/tests`): R001 to R004, R006 to R008 in `tests/it/refusals.rs` (R007 and R008 also in `aggregates.rs`, `proof.rs` and `review64_lists.rs`), R005 (retired, never made) by `the_retired_r005_is_never_made`, Y001 to Y010 in `tests/it/verifier.rs`. R009 is bench-ir's (`tests/it/gpu_slots.rs`, `review60f_sites.rs`), and `[decide.gpu]`'s own `ok` and `bad` tests are `crates/bench-ir/tests/it/decide_gpu.rs`.

## Traps

- **A golden differs after you edited the Bench text above a lambda** → spans hold source offsets (a lifted lambda's name is its declaration's and its number there: `lambda_0_shade_0`); read the diff, then `BLESS=1 cargo test -p bench-gpu`. (confirmed 2026-12-06)
- **The emitted GLSL is compiled only in a browser** → no validator is installed and zero crates; the goldens pin the text, and `node scripts/gpu-parity/cli.js check` compiles and draws it in WebKit's WebGL2 and holds it to the interpreter. (confirmed 2026-12-07)
- **A uniform's table order is not the author's parameter order** → a top-level param is added when first read, a capture at its parameter index; use `leaf` and `source`, never position. (confirmed 2026-12-06)
- **A guard differs from Bench on a signed zero** → `wb_pow(-0.0, <odd negative>)` gives `+inf`, and GLSL cannot see `-0.0` to do better; NaN is best effort too (no reliable `isnan` in ES 3.00). (confirmed 2026-12-06)
- **`for <i> in <a> ..< <u32>` does not check** → Bench's ranges are `int`, so a `u32` counter exists in the LIR and verifier but no Bench source reaches it yet. (confirmed 2026-12-06)
