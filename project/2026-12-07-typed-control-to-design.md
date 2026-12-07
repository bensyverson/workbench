# Typed Control `to:`: design (2026-12-07, leaf B7gMem)

**Status: stopped at a language fork, nothing built.** Ben ruled today that "the Bench way would be strongly, not stringly typed": a Control's `to:` (VIEWS.md `[control.to]`) is declared `to: String? = none` in `kit/bench/packages/view/view.bench`, and bench-check reads it through a special case (`crates/bench-check/src/modcontrol.rs`: `Cx::control_target`, `Sema::control_to`, A087 `CONTROL_TO`, A088 `CONTROL_TO_TYPE`, called from `ctor.rs`'s `make_fields`). A to-Control is typed `Control<error>` (`modui.rs` `controls_of`). This note picks the spelling, then shows why no typed declaration of `to` exists in Bench as the language stands, and asks which rule should give.

## What exists

- **Paths:** `Path<T>` is one type (`TyKind::Path`); a target is written as the read it names in a place typed `Path<T>` (`[path.target]`), checked by `modpath.rs` (`coerce_path`, `generic_path`, A082 for a computed one). `set`, `bind`, `edit` and Grip moves are already declared in Bench with `Path<T>` parameters, generic functions that keep the address as text (`"{to}"`).
- **The built Control:** bench-eval (`crates/bench-eval/src/ui.rs`, `target_address`) calls the `to` lambda with the chosen Program and stores the resulting address string, `<program>.<field>…`, in the kind's `to` field. Any design below that keeps the lambda keeps that address shape unchanged, so wb-ui and to65's write-back and part-local work read the same thing.
- **Users of `to:` in Bench:** Rust tests only (`crates/bench-check/tests/it/views_decls.rs`, `crates/bench-eval/tests/it/views_decls.rs`, `crates/wb-core/tests/it/live_control_to.rs` and `review_control_to_probes.rs`, `crates/wb-ui/tests/it/controls_to.rs`). No `.bench` under `examples/`, `web/test/fixtures` or `kit/` uses it. (The `*.ui.js` and `kit/**/test/*.js` hits are the retiring JS kit's own `to:`.)

## The spelling: keep the lambda, typed `(<B>) -> Path<T>` (recommended)

`to: (p) => p.<field>.value`. A Control is declared once per block, not per Program, so its target is a key path *relative to* the Program: a function from the builder to a place, which is what Swift's `KeyPath<Root, Value>` is. The body is a path written as the read in a place typed `Path<T>`, exactly `[path.target]`. It needs no new syntax and migrates no source.

Passed over:
- **The read with `p` in scope** (`to: p.<field>.value`): there is no `p` at a Control entry, so this needs a name bound by magic. Right if Control entries became functions of the Program (`control <name>(p: <B>) = …`), which nothing else needs.
- **A key-path literal** (`\.<field>.value`): a second spelling of a path beside the read every other target uses, against the smaller-surface rule. Right if *every* target moved to it (Grips, `set`, `bind`, `edit`), which would also let a path carry its root's type.

## Where it stops: three types Bench cannot write

To declare `to` in view.bench the field needs a real type, and the to-Control needs a real `Control<R>`. Each part runs into a rule of LANGUAGE.md:

1. **`T` per case.** `to` holds a different `T` in each Control, so the case needs a type parameter: `number(…, to: ((<B>) -> Path<T>)? = none)`. `[gen.functions-only]` says unions are not generic, except `[case.type-var]`, whose `<T>` must appear in a typed name `<Name><T>` (`[decide.case-type-var]`). A `<T>` fixed by a `Path<T>` field is a new exception. `<B>` is a second one: it is fixed by the `ui <B>` head, not by the case's own fields.
2. **Which `T` a kind plays.** `.number` plays `f64` or `int`, `.vector` `vec2` or `vec3`, `.choice` any enum, `.pick` any kind of name, `.points` `[vec2 max <n>]` for any `<n>`. For the type checker to match a kind to its target, a case's `<T>` needs a constraint. `[none.list]` excludes "constraints on a type parameter (traits, interfaces, protocols)". `<T in f64, int>` (the spelling `name <K><T in …>` uses) covers `number` and `vector`, but "any enum", "any name kind" and "a list of `vec2` of any max" have no spelling short of traits.
3. **`Control<{ value: T }>`.** Bench's records are nominal; there is no structural record type, and `[none.list]` excludes generic records, so `record Value<T> { value: T }` cannot be declared either. A to-Control has no record type to put in `Control<R>`, so `send(<it>, .(value: …))` has nothing to build `.(…)` against.

So any typed `to` changes the language's generics rules, and that is Ben's call, not a leaf's.

## Options

- **(A) Narrow exceptions, kit rule for the fit (recommended).** Extend `[case.type-var]`: a case may write `<T>` for a type that a `Path<T>` its own fields give fixes (the to-lambda's result, as a typed name's lambda fixes it today), and a `ui <B>` block's Control kinds see the block's builder as `<B>`. Let the view package declare one record whose field type a `<T>` fixes, `record Value<T> { value: T }`, so a to-Control is `Control<Value<T>>` and `send` and `play` check it as any Control's. The kind-to-`T` fit is not in the type: it is `[control.kinds]`, the one rule every Control's record already meets, judged on `Value<T>` as on an Event input's record. What retires: `Cx::control_target`, `Sema::control_to`, `ControlTo`, `kind_target`, A087 (a wrong lambda is the ordinary function-type mismatch, an untyped bare lambda A034, a computed body A082) and A088 (its cases become the existing `[control.kinds]` code, A086 `CONTROL`). What stays special: the ui block binding `<B>`, as it already makes a view take `p: <B>`. Right because it keeps traits out and adds only what a declaration of the view package itself needs; it is how `[case.type-var]` came in.
- **(B) Constrained type parameters.** Add `<T in <types>>` to cases and functions, plus constraint words for `enum`, `name` and `[vec2 max _]`, and the type checker matches kind to target with no kit rule at all. Right if Bench wants traits in general (other kit APIs would use them: `play`'s value is special-cased the same way today, `call.rs` `check_play_value`). It reverses a `[none.list]` entry.
- **(C) Per-kind concrete cases.** `number(to: Path<f64>?)` beside an `integer` kind, `vector2`/`vector3`, and so on, with no generics. Grows the kind list, and still cannot type `choice`, `pick` or `points`. Right only if those three dropped `to:`.
- **(D) Leave it.** The special case stays, the field's declared type stays `String?`. Right if typed Controls wait for the language's next generics round.

## If (A) is chosen: the build

Tests first, in `crates/bench-check/tests/it/views_decls.rs`: a `.number` over a `String` target refused by the `[control.kinds]` code (not A088); a lambda with two parameters refused by the ordinary function check (not A087); `send(<to-control>, .(value: 2.0))` accepted and `.(value: "x")` refused; `play` naming a to-Control checked against `T`. Then the checker (typeres for a case's `<T>`/`<B>` and `Value<T>`, ctor without the hook, modcontrol's kinds rule taking a record either way, `controls_of` giving `Control<Value<T>>`), view.bench's eight `to:` fields and `Value<T>`, LANGUAGE.md `[gen.functions-only]`/`[none.list]`, MODULES.md `[case.type-var]`/`[decide.case-type-var]`, VIEWS.md `[control.to]` and "What does not check yet", bench-check's README code table. bench-eval and wb-ui need no change: the address shape is the same.
