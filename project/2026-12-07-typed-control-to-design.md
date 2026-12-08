# Typed Control `to:`: design (2026-12-07, leaf B7gMem)

**Status (typed66b, session 66): Ben chose option (A) after typed66 showed (E) needs labeled and leading-dot function calls and two renames; (A) is built.** The section *(A): as built* below is the current design. *Ben's ruling* and *(E)* record the option he first chose and why the build stopped; *What exists* onward is path65's note, the record of options A to D.

## (A): as built

Writers keep one spelling, unchanged: `control <name> = .<kind>(<key>: <value>, to: (p) => p.<path>)`.

- **The view package declares `to` in Bench.** Each kind with a value has `to: ((B) -> Path<T>)? = none`, and a choice has `label: ((T) -> String)? = none` (`kit/bench/packages/view/view.bench`). `B` and `T` are the case's binders: MODULES.md `[case.type-var]` now lets a key-path field `(<B>) -> Path<<T>>` introduce them (`typeres.rs` `case_binders`); only the view package declares one, and there alone a function field may be optional.
- **The place fixes them.** A Control entry is the place its case is made in (`Cx::case_place`, set by `modcontrol.rs` `check_control`): `B` is the `ui` block's builder, so `p` needs no type; for a Control of an Event input, `T` is the input record's `value`. With `to:`, the lambda fixes `T`: a lambda whose expected result is an open `Path<T>` reads its body as a key path (`sigcall.rs` `lambda_expr`, as `unify_arg` reads a generic `Path<T>` argument), and the path's type, range included, binds `T` (`ctor.rs` `make_key_path_case`). The other fields are then checked as written with `T` replaced, so `label:` over another enum is the ordinary A007.
- **`record Value<T> { value: T }`** is the one generic record (LANGUAGE.md `[gen.functions-only]`, `[none.list]`): `TyKind::RecordOf(<decl>, T)`, read through `Cx::record_fields`; a writer may name `Value<f64>` and call `Value(value: <v>)`; a generic record anywhere else is A089. A to-Control is `Control<Value<T>>`: `check_ui` checks the Control entries before the views and puts their types in `Sema::ui_controls`, so `send(<it>, .(value: <v>))` and `play(<it>, <v>)` check `<v>` against `T`, range included.
- **`[control.kinds]` is one function**, `kind_fits`, judged once per entry on the record the Control plays (the input's, or `Value<T>`), A086. An input's number must be ranged (the range is the slider's); a target's need not be. For a target the message names what fits: "`.number` plays a number (`f64` or `int`), and the target of `to:` is `String`." with "Use `.text` for a `String` target, or point `to:` at a number (`f64` or `int`)."
- **The writer's bar** ("an int slider on a float parameter just works"): the target decides. A `.number` on an `int` target is `Value<int>` and steps in whole numbers (wb-ui reads the target's type, as before); on an `f64` target `step: 1` makes a whole-number slider of a float parameter; `send(<f64 control>, .(value: 2))` is accepted (an `int` literal in an `f64` place); a fraction to an `int` target is refused; a `.number` on a `String` target is refused naming `.text`.
- **Retired:** `Cx::control_target`, `Cx::control_label`, `Sema::control_to`, `ControlTo`, `kind_target`, `ctor.rs`'s hook, A087 (now A011 for two parameters, A007 for a block body or a non-lambda, A082 for a computed body) and A088 (now A086).
- **Unchanged:** bench-eval's `target_address` still replaces the lambda with the address string `<program>.<field>…` that wb-ui and the write-back read; `UiEntryInfo::target` still holds the path's type. bench-ir refuses a `Value<T>` (a view's value, never lowered).
- **Not done:** an `int` *expression* (not a literal) given where an `f64` goes is still refused, as everywhere in Bench (`[none.list]`: no implicit conversions); widening that is a language question, not this leaf's. A name that reads a to-Control from outside its `ui` block before the block is checked sees `Control<error>` (VIEWS.md "What does not check yet").

## Ben's ruling (session 66)

"Fine as long as it's intuitive for writers. Can we make it so that the expected thing just works? e.g. wiring an int slider to a float parameter?" He chose a fifth option, (E): each Control kind (`number`, `vector`, `choice`, `pick`, `points`, `text`, `toggle`, `color`, `buttons`, `triggers`, `record`) becomes a generic **function** of the view package, as `set<T>` and `bind<T>` already are, returning a kit-provided generic `ControlKind`, so a Control is typed by its value and `send`/`play` on a to-Control check against it like any other Control's. Which value type a kind takes (number: `f64` or `int`; choice: any enum; pick: any kind of name; points: `[vec2 max <n>]`; …) stays the shared `[control.kinds]` rule, judged once. Both special cases retire: `to:` (`Cx::control_target`, `Sema::control_to`, A087, A088, `ctor.rs`'s hook) and a choice's `label: <fn>` (A086's function check in `modcontrol.rs`), which become ordinary function-argument checks.

The main thread's rules from his ask: the target decides the value type (a number Control on an `int` target steps in whole numbers by itself, on an `f64` one in fractions, with nothing declared); an `int` value written to an `f64` place is accepted; refuse only what cannot be made sensible (a number on a `String` target), with a message that says what would work; and writers keep writing `control <name> = .number(look: .slider, to: (p) => p.<path>)`, one spelling.

## (E): Control kinds as generic functions (superseded by (A))

### The declarations

In the view package (or a kit package of its own, see clash 1), one function per kind, each parameter the case's field of today:

```
export fn number<B, T>(step: f64? = none, unit: String? = none, curve: Curve = .linear, look: NumberLook = .slider,
  keys: Nudge? = none, axis: int? = none, midi: Midi? = none, to: ((B) -> Path<T>)? = none,
  perFrame: int? = none, latency: Latency = .frame) -> ControlKind<B, T> { return .number(step: step, …, to: to, …) }
export fn choice<B, T>(look: ChoiceLook = .auto, label: ((T) -> String)? = none, keys: Cycle? = none,
  to: ((B) -> Path<T>)? = none, perFrame: int? = none, latency: Latency = .frame) -> ControlKind<B, T> { … }
export fn buttons<B, T>(keys: [[Key]] = [], gamepad: [int] = [], perFrame: int? = none, latency: Latency = .frame) -> ControlKind<B, T> { … }
```

and so on for each kind; `buttons`, `triggers` and `record` take no `to:`. The `ControlKind` union of today stays as the value a built Control holds at run time (renamed, say `ControlCase`, since `ControlKind` becomes the typed name), its `to:` and `label:` fields typed with the kit's erased `Value` (`Handle::Value`, today the workbench package's) so the functions can store the lambda; bench-eval's `target_address` replaces it with the address string `<program>.<field>…` exactly as now, so wb-ui and the write-back read the same shape.

- **`ControlKind<B, T>`**, a built-in typed name like `Path<T>` and `Control<R>` (`TyKind::ControlKind`): `B` the `ui` block's builder, `T` what the Control plays: the value for a one-value kind, the record for `buttons`, `triggers` and `record`. It is made only by a kind function, from a `ControlCase`. It needs `B` as well as `T`, which the ruling's `ControlKind<T>` left out: the to-lambda `(p) => p.<path>` has no declared parameter type, and nothing in the call's arguments says what `p` is, so the place must (below).
- **The Control's type.** A Control that plays an Event input stays `Control<R>`, `R` its record. A to-Control becomes `Control<{ value: T }>`, so `send(<it>, .(value: 2.0))` and `play` check against `T`. Bench has no structural or generic record, so `{ value: T }` is one more checker built-in (`TyKind::Played(T)`, shown `{ value: T }`, made only by `.(value: <v>)` in its place, at run time a record of one field so wb-ui's `Record::read` reads it as now). A to-Control's `T` is known only once its entry is checked, so `check_ui` checks Control entries before views and `controls_of` reads their types (today it gives `Control<error>`).
- **`[control.kinds]`** becomes one function, `kind_fits(<kind>, T, input|target)`, called once per entry after the call is checked: the table of `kind_target` and the record checks of `check_control` together, A086 for both (A088 folds in). Its message names the kinds that would fit: "`.number` plays a number, and the target `p.title` is `String`: use `.text`, or point `to:` at a number." An Event input's record keeps its extra demands (a number's value is ranged, a buttons record is all `bool`, the keys counts).
- **What the target decides, with nothing declared:** `T` is the target's type, range included, so a number on `int` steps in whole numbers and on `f64` in fractions (wb-ui already reads the target's type; nothing new); an `int` literal in a `T = f64` place is the ordinary literal rule.

### What (E) needs from the language, beyond the ruling

The ruling assumed "function generics already exist, so this adds nothing to the generics rules for user code". By reading `sigcall.rs`, `ctor.rs` and LANGUAGE.md (not run), keeping the writer's spelling needs three things functions do not have, which one rule can carry:

1. **A leading-dot call that calls a function.** `.number(…)` in a `ControlKind` place resolves, today, only to a case or a member (`ctor.rs` `dot_expr`).
2. **Labeled arguments.** A function takes its arguments by position only, and a label is refused (`[settle.construct]`, `[call.args]`, `sigcall.rs` LABEL). `.number(look: .slider, to: …)` labels and skips; `number` has ten parameters. bench-eval fills only *trailing* defaults (`interp.rs` `call_fn`), so a labeled call with gaps needs its `CallInfo` to say which parameter each argument fills (the IR lowering already takes a missing argument with its default, `args_in_order`).
3. **The place fixes a type parameter.** `[gen.inference]` takes types from the arguments only. A Control that plays an Event input gives no argument that fixes `T`, and none gives `B`; the entry's place (`ControlKind<<B>, <the input's value or record>>`, or `ControlKind<<B>, _>` with `to:`) must, before the lambda is typed.

Proposed as one rule in LANGUAGE.md, narrow:

> **[call.leading-dot]** **A leading-dot call may call a function of the place's type.** `.<f>(<label>: <value>, …)` where a `<X>` goes, when `<X>` has no member or case `<f>`, calls the function `<f>` that the package providing `<X>` exports with the result type `<X>`. Its arguments are labeled with the parameter names, in any order, each at most once, and a parameter with a default may be left out, as a case's fields are (`[settle.construct]`); `.<f>` with no parentheses calls it with none. The place fixes the type parameters of `<X>` the arguments leave open (`[gen.inference]`).

### Two clashes: where (E) cannot keep today's spelling

- **Clash 1, `text`.** The view package already exports `fn text(value: String) -> Node`, used in nearly every view; functions have one namespace per package and no overloading (`[call.no-overloading]`), so a `text` kind function cannot sit beside it. Options: **(1a) the kind functions live in a kit package of their own** (`control`, built in as `view` is), the package `[call.leading-dot]` looks in for `ControlKind`, so `.text(…)` there and `text(…)` in a view never meet and no writer imports it (recommended: no spelling changes); (1b) rename the kind (`.words(…)`): migrates three `.bench` uses and the docs; (1c) rename the node function: migrates every view.
- **Clash 2, `record`.** `record` is a reserved word (`[settle.keywords]`), so `fn record` cannot be declared, and `control <name> = .record` is the most written Control (12 of 34 uses in `.bench` files). Options: **(2a) rename the kind**, `.fields` or `.any` (recommended `.fields`: it plays a record's fields), migrating those 12 and the tests (38 Rust test files declare Controls; most use `.record`); (2b) let a function be *declared* with a reserved name when it is only ever reached by a leading dot, a second exception to `[settle.keywords]`; (2c) keep `record` a case of a non-generic union beside the functions, two mechanisms for one thing (against the smaller-surface rule).

Recommended: 1a and 2a: one new rule, one renamed kind, the rest of the writer's spelling unchanged.

### The build, once the clashes are decided

Tests first in `crates/bench-check/tests/it/views_decls.rs` (the spelling-free ones are already there, `#[ignore]`d with the reason `B7gMem (E)`): a `.number` on a `String` target refused by A086 naming `.text`; `send(<to-control>, .(value: "x"))` refused and `.(value: 2.0)` accepted; a two-parameter lambda refused by the ordinary function mismatch (not A087); a choice's `label:` over another enum refused by the ordinary mismatch (not A086's function check). Then, in order: the rule's three parts in `ctor.rs` `dot_expr` and `sigcall.rs` (labels mapped to parameters, a place binding before phase 1, `CallInfo` gaps) with bench-eval's `call_fn` taking gaps; `TyKind::ControlKind` and `TyKind::Played` through `ty.rs`, `typeres.rs`, `infer.rs`, `cx.rs`, `ctor.rs` `anon_record` and bench-ir's `ir_ty_in`; the kind functions and `ControlCase` in the kit (with the manifest's SRI digests); `check_ui` checking Controls first; `modcontrol.rs` down to `kind_fits` (retiring `ControlTo`, `control_target`, `control_label`, `kind_target`, A087, A088 and `ctor.rs`'s hook); bench-eval's `ui.rs` reading the kind from the call (the address shape unchanged); the `.record` rename across `examples/`, `kit/`, `web/test/fixtures` and the Rust tests; LANGUAGE.md (`[call.leading-dot]`, `[gen.inference]`'s pointer), MODULES.md, VIEWS.md (`[control.to]`, `[control.kinds]`, `[gesture.options]`, "What does not check yet"), bench-check's code table. Non-founding workbench to serve: the FM synth (its Controls play Event inputs, so it exercises the place fixing `T` from a record).

## Earlier note (path65): options A to D

Ben ruled today that "the Bench way would be strongly, not stringly typed": a Control's `to:` (VIEWS.md `[control.to]`) is declared `to: String? = none` in `kit/bench/packages/view/view.bench`, and bench-check reads it through a special case (`crates/bench-check/src/modcontrol.rs`: `Cx::control_target`, `Sema::control_to`, A087 `CONTROL_TO`, A088 `CONTROL_TO_TYPE`, called from `ctor.rs`'s `make_fields`). A to-Control is typed `Control<error>` (`modui.rs` `controls_of`). This note picks the spelling, then shows why no typed declaration of `to` exists in Bench as the language stands, and asks which rule should give.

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
