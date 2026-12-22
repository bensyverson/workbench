# Bench modules: defining a language

**Read to the end**: this file is longer than one read of an agent's file tool. A reader that returns part of a file must be called again from where it stopped.

**This is the spec for modules.** The module checker and the build-time interpreter in `crates/bench-check` and `crates/bench-eval` are built to it, and their tests and diagnostics cite its rules by id. It adds to [LANGUAGE.md](LANGUAGE.md), whose rules all still hold; a module rule never weakens a core rule unless it says so and names the core rule.

**Rule ids** work as in LANGUAGE.md: an area and a name in bold brackets, stable, never reused. **An id is unique across LANGUAGE.md and this file**, so a test or a diagnostic may cite either without naming the file. The last sections hold rules that make explicit what an implementer would otherwise guess (Settled) and rulings on gaps (Decided).

**[mod.guarantee]** A workbench is a small language of its own plus the tools around it. You define the language in a Bench **module**, and people write **Programs** in it: a Program is a chain of calls that describes one thing (a sound, a grammar and its input, a lens system, a level). The module also says what happens when a Program runs. Everything a module holds is Bench, checked by the same checker and run by the same interpreter as the core: **there is no way for a module to run JavaScript** (no hook, step, lambda or renderer may be JavaScript), so every module lowers to every backend the core does.

**[mod.serves]** Every rule here serves workbenches other than the founding three (DMG, fields, data). The ones it is checked against: **the FM synth** (operators declared by name, a modulation matrix of tuples, ranged settings, a velocity-curve lambda, params), **the PEG playground** (languages named by a data file, inputs merged in order across cases, derived outputs), and **Lens Bench** (surfaces and glasses from a catalog file, ranged geometry, `check` with sites). The kit hardcodes no workbench's vocabulary: every step name, problem, port and state field is the module's own.

Syntax shown as `<name>` is a placeholder, as in LANGUAGE.md (`[guarantee.placeholders]`).

## The parts of a module

**[mod.parts]** A module file is an ordinary Bench file (`[lines.edition]`) that may also hold these declarations:

```
bench 1
use "<file>.bench" { <function>, <Type> }

record <Rec> { <field>: <T>, <field>: <T> = <default> }
name <Name>
pub builder <B> { <field>: <T>, … }
union <Problem> { <case>(<field>: <T>), <case> }
file <constant>: <T> = "<path>"
pub language <B> { <hooks> }
```

- **[mod.order]** Declarations may come in any order (`[lines.decl-order]`), `use`s first.
- **[mod.files]** A module may be split over several files with `use`, which imports records, unions, aliases, name kinds, builders, constants, files and functions alike (`[lines.imports]`).
- **[mod.kit-names]** **What the kit gives without a `use`:** the types `Report`, `Level`, `Site`, `Clock`, `Time`, `Rng` and `Param< <T> >`, and the functions `site(…)`, `param(…)` and `reads(…)`, each described below. They are in the core prelude of every file (`[decide.kit-prelude]`). `Mono` and `Stereo` join them (`[audio.output]`), named bare as `Time` is, never declared by a package.

## Packages

- **[pkg.package]** A **package** is a module's files together. Another module or a Program imports from it with `use <package> { … }`, or with `use <package>` alone to reach every export as `<package>.<name>` and bring nothing in bare (`[lines.imports]`).
- **[pkg.export]** **`pub` shares within the package; `export` shares beyond it.** A declaration marked `pub` can be imported by the other files of its package (or of its Program) with `use "<file>.bench"`, never in scope unimported; one marked `export` is that and also importable by whoever `use`s the package. `export` goes where `pub` goes: `export fn …`, `export record …`, `export let …`, `export name …`, `export builder …`. Unmarked stays private to its file (`[lines.pub]`). `export` in a file that is not part of a package is refused, with a fix-it to `pub`: nothing is outside it to export to.
- **[pkg.prelude]** LANGUAGE.md's rules for names apply across packages: the core is a prelude (`[lines.core-prelude]`), so a module may export its own `min` or `count`, and a Program that imports it gets that one (the core's is `core.min`).
- **[pkg.clash]** Two packages, or a package and your own declaration, that give one name are told apart with `<package>.<name>` or renamed with `as`, a type as well as a function (`[lines.clash]`). This covers name kinds and builders too: any declaration is qualified by its package's name, `<package>.<X>`.
- **[pkg.kinds-nominal]** A name kind is its module's type: two packages that each declare `name <Name>` declare two kinds, and a name of one never goes where the other is expected.
- **[pkg.targets]** **A package may promise a target, never declare a need.** Its manifest may say `"targets": [<profile>, …]` (a kit profile's name, `[gpu.profiles]`); `wb check` then holds the hooks of every Program of the workbench that uses the package's language to each named profile, and refuses an unknown name (K026). It is a test the author asks for: the needs themselves are found from the code. A generic or library function no Program reaches is not checked (it cannot be lowered with no caller).
- **[pkg.per-program]** Names a Program declares belong to that Program and that kind only (`[name.scope]`). Ports stay structural (`[port.shape]`). A workbench file names another package's Program as `<package>.<program>`.

## Number ranges

**[range.type]** `f64 in <lo>...<hi>` and `int in <lo>...<hi>` are number types that hold only values from `<lo>` to `<hi>`, both included. Either bound may be negative (`f64 in -<n>...<n>`). Use them for fields a person sets: the bounds become the checker's rule, a slider's ends and a drag's limits. *(For the GPU: `f32 in <lo>...<hi>` too, the same in every way, so a float can be clamped before it becomes an integer, `[gpu.whole]` in "GPU functions".)*

- **[range.subtype]** **A ranged number is still a number:** it goes anywhere its base type (`f64` or `int`) goes, with no conversion. **So is its optional:** `f64 in 1...12000?` goes where `f64?` is wanted, as a value and as a `Path<f64?>`; the other way, a plain `f64?` into a ranged optional place, is refused as a plain `f64` into a ranged place is.
- **[range.default]** A ranged field may have a default, `<field>: f64 in <lo>...<hi> = <default>`, and so may an `int in` field. The default is checked against the range.
- **[range.function-types]** **A range may stand in a function type:** `(f64 in <lo>...<hi>) -> f64 in <lo>...<hi>`. A lambda's result is a return like any other: into a ranged return type it needs `.clamped()` or a conversion (`[range.into]`).
- **[range.literal]** A number literal written for a ranged place is checked where it is written: out of range, it is refused when checked, never a trap.
- **[range.into]** **The other way, a plain number into a ranged place** (a field, a return, an argument, a `var` typed with a range) needs one of:
  - `<x>.clamped()`, held to the range of the place it goes to. `<x>` is the range's own type (an `int` for `int in`, an `f64` for `f64 in`, an `f32` for `f32 in`): a `u32`, a `u8` or an `f64` into an `f32` range is refused (A007) with the tip to convert first, as `int(<x>)`, because a clamp converts nothing;
  - a conversion to the ranged type, which traps `conversion` when the value is out of range, as `int(<x>)` does (`[decide.range-conversion]`).

## Names a Program declares

**[name.kind]** `name <Name>` declares a kind of name. A Program declares each name of that kind by writing it as a bare identifier, with no quotes, in a builder field keyed by it (Builders, below): the `name` line says the kind exists, and the declaring field is where a Program's names of it come from. After that, a field or argument of type `<Name>` takes only a declared name: a typo is refused with the nearest declared name (`[decide.did-you-mean]`).

- **[name.scope]** Names may be used before the call that declares them. The whole chain is one scope, **nested builders' chains included**: a name declared inside a nested builder is found in that builder's value, and is usable everywhere in the Program.
- **[name.shared-spelling]** **Names of different kinds may share a spelling** (a source and a column both named `<n>`): the type of the place decides which is meant.
- **[name.once]** Each name is declared once in a Program, unless its kind is `shared` (`[typed.shared]`).
- **[name.value]** A name is a value: it can be stored in a record, a list, a map key or the state, and compared with `==` and `!=`.
- **[name.pub]** `pub name <Name>` lets other files of its package `use` the kind, and `export name <Name>` lets other packages too (`[pkg.export]`). Files of one module may `use` each other (without a cycle, `[decide.file-imports]`).
- **[name.place]** **A bare identifier in a place typed `<Name>` is that kind's name**, even if a `let` has the same spelling (a Program `let <x>` and `.<f>(<x>)` naming a declared `<x>`). `[decide.name-vs-local]` says which wins when a local of the same kind has the spelling.
- **[name.text]** **A name as text:** in a string's braces it prints as the identifier the Program wrote (`"{<n>}"`), and `String(<n>)` gives that text.
- **[name.read]** **Reading by a name never fails:** for a builder field `<f>: [<Name>: <T>]`, `<p>.<f>[<n>]` with `<n>: <Name>` gives a `<T>`, not a `<T>?`. A map of your own keyed by `<Name>` (in the state, say) reads as any map does: `<T>?`. (Where this holds exactly: `[decide.plain-read]`.)

## Names that carry a type

**[typed.kind]** `name <Name><T in <T1>, <T2>, …>` declares a kind of name each of which carries one of the listed types, as a table's column carries the type of its cells: `name <Name><T in f64, String, bool>`. `<Name><f64>` is a name of this kind whose type is `f64`. `<Name>` alone is one of any of the listed types, so a `[<Name>]` may mix them.

- **[typed.list]** The list is the module's choice: `name <Name><T in int, f64, String>` lists `int` beside `f64`, for a count in a column. What a listed type may be: `[settle.typed-list]`.
- **[typed.declaring-field]** **The field that declares a name fixes its type.** `<f>: [<Name><f64>: <Item>]` declares names whose type is `f64`; where a Program chooses the type, give one field per type. In `<f>: [<Name><T>: (<P>) -> <T>]`, each name's type is its own lambda's result type, and in `(<P>) -> <T>?` the same without the `?` (a lambda that may give nothing). A bare name in a Program has the type its declaring field fixes wherever the Program uses it, before or after the step that declares it (`[mod.order]`), including a name a case's or field's lambda declares (`.derive(<n>, make: (<r>) => ...)` gives `<n>` the lambda's result type to a read in a step before it, when the lambda checks on what is known by then, so a lambda that reads a name typed by a later lambda waits for its own step), so a lambda that reads `<m>[<c>]` with such a name gets `<T>?`, not `<Name>.Value?`. A loop over a `[<Name><f64>: <V>]` field, and its `.keys`, give `<Name><f64>` names.
- **[typed.per-entry]** **In `[<Name><T>: <V>]`, the `<T>` belongs to each entry:** each entry's value type uses its own key's type. The type is complete as written, so it may stand anywhere a type goes (a field, a parameter, a return, a case's field, an alias) with no type parameter on the function around it: `type <Row> = [<Name><T>: <T>]`, `fn <f>(<r>: <Row>, <make>: [<Name><T>: (<P>) -> <T>?])`.
- **[typed.read]** **Reading such a map.** With `<c>: <Name><f64>`, `<m>[<c>]` is an `f64?`, and `<m>[<c>] = <x>` takes an `f64`. With `<c>: <Name>` (any of the listed types), `<m>[<c>]` is a `<Name>.Value?`, a value of whichever listed type `<c>` carries.
- **[typed.value]** **A `<Name>.Value`** compares with `==`, `!=`, `<`, `<=`, `>` and `>=` to another `<Name>.Value` (no comparison across types without an explicit conversion, as everywhere in Bench). The checker enforces it: when the kind lists one type, any two compare; when it lists several, a value may hold any of them, so two compare only as **two reads by one name**, `<m>[<c>] < <m2>[<c>]` or `let`s holding such reads, with `<c>` a `let`, a parameter or a loop name, never assigned: both are of `<c>`'s type, whichever it is. Any other comparison of two such values, or of lists, records or optionals holding them, is refused (A036): compare after a typed read (with `<c>: <Name><f64>`, `<m>[<c>]` is an `f64?`). As map keys, set members and to `contains` and `indexOf`, values of two types are different, never equal. A `<Name>.Value` prints in a string's braces, tests `== none` as an optional, may be a map key or a set member, alone or in a list, and copies into another such map once the read is known to be there: `if <m>[<c>] != none { <m2>[<c>] = <m>[<c>] }`. (Without the test, `<m2>[<c>] = <m>[<c>]` is refused as any optional is, unless `[decide.plain-read]` makes the read plain.) `<` on `bool` puts `false` first.
- **[typed.value-write]** **A `<Name>.Value` may be written by an untyped name**, `<m>[<c>] = <v>` with `<c>: <Name>` and `<v>: <Name>.Value`, wherever it came from. *(What happens when `<v>`'s type is not `<c>`'s: `[decide.value-write]`.)*
- **[typed.value-list]** **`<Name>.Value?` is a type like any other:** it may be a list's item (`[<Name>.Value?]`), and such a list may be a map key, as a group's key is.
- **[typed.together]** **A name and its value that come out together keep their shared type:** the key and value of one entry of `[<Name><T>: (<P>) -> <T>]`, or the fields of one case that share a `<T>` (`[case.type-var]`). So `for (<c>, <f>) in <p>.<field> { <m>[<c>] = <f>(<x>) }` is accepted. A `for (<c>, <v>) in <bag>` over a `[<Name><T>: <T>]` gives `<v>` the type `<Name>.Value`, as `.values` does (`[settle.typed-values]`).
- **[typed.is-a-name]** **A typed name is a name of its kind:** a `<Name><f64>` goes wherever a `<Name>` is expected (into a `[<Name>]`, say), and `[new <Name><f64>]` declares typed names in a list field. The other way, a `<Name>` into a `<Name><f64>` place, is refused: there is no test of a name's type. A typed name goes where a name goes one by one, not as a container: a `[<Name><f64>]` is no `[<Name>]`, as with any list's item type.
- **[typed.generic]** A typed name may be passed to a generic function (`[gen.inference]`): `fn <get><T>(<m>: [<Name><T>: <T>], <c>: <Name><T>) -> <T>?`. Inside it, `<T>` is one of the kind's listed types, so a `<T>` from it may also use `<` when every listed type orders.
- **[typed.generic-alias]** **A function's `<T>` and an alias's per-entry `<T>` meet at the read:** indexing a `[<Name><T>: <T>]` by a name typed `<Name><X>` gives `<X>?` and takes an `<X>`, whether `<X>` is a listed type or the function's own type parameter. So `fn <put><T>(<row>: inout <Row>, <c>: <Name><T>, <v>: <T>) { <row>[<c>] = <v> }` checks, with `<Row>` the alias above. **An empty cell is an absent key:** a row holds only the cells it has, so reading a column the row lacks gives `none`, and a cell has no empty value of its own type; use `<X>?` where a caller must handle it, and test `<row>[<c>] != none` before using it as an `<X>`.
- **[typed.shared]** **One name declared in several places:** `name <Name><T in …> shared` lets a Program declare the same name more than once, each time with the same type, and the declarations are one name. Use it where one thing is listed in several places, as a column is in every table that has it. A second declaration with another type is refused. `shared` works on an untyped kind too: `name <Name> shared`.

## Names a data file declares

**[dataname.kind]** `name <Name> from <file constant>.<path>` declares a kind of name whose names are the strings at `<path>` in a file (Files, below): `<path>` goes down through records and into lists with `[]`, as `<catalog>.<items>[].<id>`. A Program writes one as a bare identifier, as it writes any name, and a typo is refused with the nearest. Use this wherever a Program picks something a data file lists (a language in the PEG playground, a glass in Lens Bench), so no string stands for it.

- **[dataname.entry]** `<n>.entry` gives the record in the file the name came from (the item of `<items>` holding it), never `none`.
- **[dataname.glob]** **`name <Name> from <glob constant>`** (a `file` glob, `[file.glob]`) declares one name per matching file, its file name without the extension. `<n>.entry` is that file's value.
- **[dataname.in-module]** **In the module's own code** such a name is written `<Name>.<id>`, or `.<id>` where the type is known, as an enum's member is: `<field>: <Name> = .<id>` gives a builder field a default.
- **[dataname.from-text]** **From run-time text:** `<Name>(<text>)` gives a `<Name>?`. A field of type `<Name>` in an event input's record is checked when the record arrives, and one whose text is no such name is refused there, so `step` only ever sees names. This holds for a kind the Program declares, too (`[settle.name-from-text]`).
- **[dataname.typo]** A typo in a Program is refused with the nearest name, and with every name when there are 20 or fewer.

## Builders

**[builder.decl]** A builder is a record whose fields are the steps of a chain: `pub builder <B> { <field>: <T>, … }`, its fields written as a record's (`[settle.parser-choices]`). Each field's type says how its step is called:

| Field | How a Program calls it |
|---|---|
| **[builder.once]** `<f>: <T>` | required, exactly once |
| **[builder.optional]** `<f>: <T>?` or `<f>: <T> = <default>` | at most once. An optional field's step also takes `none` (`<f>: <T>? = none` says the same as `<f>: <T>?`), `.<f>(none)`: what leaving the step out holds, written so a Control's auto can write it (VIEWS.md `[control.auto]`); a field with a default and no `?` refuses it (A007). This works for every `<T>` below too: `<f>: ((<P>) -> <R>)?`, `<f>: (<P>) -> <R> = (<x>) => <expr>` (a default lambda), `<f>: Param<f64>?`. (Parentheses around a function type are legal only before `?`, `((<P>) -> <R>)?`: an optional function. `(<P>) -> <R>?` is a function returning an optional; the formatter keeps the difference.) |
| **[builder.list]** `<f>: [<T>]` | any number of times; each call adds one item. Limits go inside the brackets, as everywhere in Bench: `[<T> min <n>]`, `[<T> max <n>]`, `[<T> min <n> max <m>]` |
| **[builder.names]** `<f>: [<Name>]` | any number of times; each call names one declared `<Name>`: `.<f>(<name>)`. As a case's only field, a list of declared names, with no label (`[arg.one-field]`): `.<case>([<name>, <name>])`; beside other fields it is labeled like them: `.<case>(<field>: [<name>, <name>], <other>: <v>)`. |
| **[builder.map]** `<f>: [<Name>: <T>]` | any number of times; each call's first argument declares a new `<Name>`. Limits as above: `[<Name>: <T> max <n>]` |
| **[builder.new]** `<f>: [new <Name>]` | any number of times; each call declares one name and holds nothing else: `.<f>(<new name>)`. As a case's only field, a list of new names, with no label (`[arg.one-field]`): `.<case>([<new name>, <new name>])`; beside other fields it is labeled like them |
| **[builder.union-list]** `<f>: [<Union>]` | each case is a step of its own, called by the case's name: `.<case>(<field>: <v>, …)`. Every call of every case goes into the one list, **in the order the Program made them**. Use it where the order across different steps matters. Limits as above. The field's own name is no step: `.<f>(…)` is refused, and the tip names the cases |
| **[builder.lambda]** `<f>: (<P>) -> <R>` | once, with a lambda (`gpu (<P>) -> <R>` when it must run on a GPU, `[decide.gpu]`) |
| **[builder.param]** `<f>: Param< <T> >` | once, with a param (`[param.make]`) |
| **[builder.nested]** `<f>: <B2>`, `[<B2>]`, `[<Name>: <B2>]` | with a chain of another builder as the argument: `.<f>(<B2>().<step>(…).<step>(…))`, or `.<f>(<new name>, <B2>().<step>(…))` for a named one |

- **[builder.one-item-per-call]** A list field adds one item per call; there is no step that takes a whole list. Each item is its own call, which is what an edit target and a diagnostic point at.
- **[builder.singular]** **Name each field for its step, in the singular:** the Program calls `.<f>(…)` once per item, so a field of operators is `operator`, read in the hooks as `<p>.operator[<n>]`. (Advice, as `[fail.prefer-optional]` is; nothing refuses a plural.)

## Arguments

These rules, and `[decide.one-field-label]`, govern the call of a **builder step**. Constructing a record or a case anywhere else follows LANGUAGE.md (`[settle.construct]`), where a one-field case keeps its label.

- **[arg.labels]** **When the item is a record**, the call passes its fields by label, in any order, and the record's defaults fill the rest: `.<f>(<field>: <v>, <field>: <v>)`. Labels are used only for a record's fields (and a case's); every other call stays positional (`[settle.construct]`).
- **[arg.one-field]** **In a builder step's call**, a record or a union case with **one field** takes it with no label (made anywhere else, it keeps its label: `.<case>(<field>: <v>)`, `[settle.construct]`): `.<case>(<v>)`. No exception: a field that is a list or map declaring names (`[<new name>]`, `[<new name>: <v>]`) takes none either.
- **[arg.name-first]** A step that declares a name takes the name first, by position: `.<f>(<new name>, <field>: <v>)`.
- **[arg.tuple]** When the item is a tuple, its parts go by position: `.<f>(<a>, <b>, <c>)`.
- **[arg.single]** When the item is a single value (not a record or a tuple), it is the one argument: `.<f>(<v>)`.
- **[arg.name-union]** **A name of one of several kinds.** A union whose cases each hold one name of a different kind, `union <U> { <a>(<n>: <Name1>), <b>(<n>: <Name2>) }`, is written with the bare name: a field `<f>: <U>` is called `.<f>(<n>)`, and the name's kind picks the case. A list field `<f>: [<U>]` is a list of names, not a union list: each step `.<f>(<n>)` adds one, the kind picking each item's case, and a case-name step is refused as the case form is (`[settle.name-union-shape]`). A case's labeled field that is a name union takes the bare name too: `.<case>(<n>, <field>: <m>)`. In a name-union place the bare name is read as a name even when a function or constant in scope has its spelling.

## Cases in a builder list

- **[case.new-name]** **A case that declares a name.** In a union used as a builder field, a case's field typed `new <Name>` declares a name, and the Program writes it first, with no label: `<case>(<n>: new <Name>, <field>: <T>)` is called `.<case>(<new name>, <field>: <v>)`.
- **[case.name-map]** A case's field typed `[<Name>: <T>]` declares one name per key: `.<case>([<new name>: <v>, <new name>: <v>])` when it is the case's only field (no label, `[arg.one-field]`), `.<case>(<field>: [<new name>: <v>, …], <other>: <v>)` beside others.
- **[case.type-var]** **A case may write `<T>` for a type its own fields fix together:** `<case>(<n>: new <Name><T>, <f>: (<P>) -> <T>)`. This is the language's exception to `[gen.functions-only]` (the kit's `Value<T>` is the other); `[decide.case-type-var]` says where it may appear. A call `.<case>(<new name>, <f>: (<b>) => …)` fixes `<T>` from the lambda's result, as a typed map field does: the result type becomes the name's type, the kind must list it, and a literal result takes the core's default (`[settle.typed-literal]`). **A key path is the other way a case's fields fix a `<T>`**: a field `<f>: (<B>) -> Path<<T>>` is a key path from `<B>` to a place of type `<T>`, so both are the case's. The place the case is made in fixes `<B>` (a `ui <B>` block's Control entry gives it the block's builder, so the lambda's parameter needs no type), and the lambda `(<b>) => <path>` fixes `<T>` to the type the path reads as, its range included; the case's other fields read `<T>` as fixed (a choice's `label: (<T>) -> String`). For a Control that plays an Event input the entry fixes `<T>` to the input record's `value` instead. Only the kit's `view` package declares such a case, its Control kinds (VIEWS.md `[control.to]`), and there alone a function field may be optional, `= none`.
- **[case.default]** **A case's field may have a default,** as a record's field does, and a call may leave it out: `<case>(<by>: <Name>, <descending>: bool = false)`.
- **[case.one-field-binder]** **A pattern on a case with one field** binds that field under any name: `.<case>(<local>) => …`, whatever the field is called, and whether or not it is named (`<case>(<T>)`). Every other pattern binds by field name (`[rec.pattern-binding]`).

## Steps with logic

- **[step.function]** **A step with logic of its own** is an ordinary function, called through the chain by `[call.ufcs]`: `<a>.<f>(<b>)` means `<f>(<a>, <b>)`.
- **[step.new-param]** A parameter marked `new` declares a name at the call: `fn <step>(<p>: <B>, <n>: new <Name>, …) -> <B> { … return <p>.with(…) }`. A builder field's step is sugar for exactly such a function.

## The builder value

- **[value.fields]** **A finished chain is a value of type `<B>`**, and the hooks read its fields as plain values: a map field is a map in the order the Program declared it, a list field a list in the order of the calls, an optional field `none` when not called (test it with `!= none`, then use it, a lambda field included: `if <p>.<f> != none { … <p>.<f>(<v>) … }`), and a field with a default its default when not called.
- **[value.name]** Every builder value also has `<p>.name: String`, the name of the Program's `let`.
- **[value.holds-functions]** **A builder value is the only record that may hold a function**, anywhere inside it: in a function-typed field, or in a case of a union item in a list field. A record item may not (a record declared with a function field is A032, builder item or not): a union case is the item that holds one. It never changes once built. The view package's `Node` is the one union besides that may hold one, in its `surface` case, as a value of a view's render only (VIEWS.md `[gpu.surface-value]`). At run time the hooks get it as `<p>`, and call a lambda field as `<p>.<f>(<args>)`. What may be done with a value read out of it that holds a function: `[decide.function-holders]`.

## Worked example: typed names, declared and read back

This shows `[typed.per-entry]`, `[typed.together]`, `[case.type-var]`, `[case.one-field-binder]` and `[check.reads]` together. `<Key>` is a kind of name whose names carry a type; `<Step>` is a union list field, one case declaring one name, another declaring several.

```
name <Key><T in f64, String, bool> shared
type <Bag> = [<Key><T>: <T>]                        // each entry's value has its own key's type

union <Step> {
  <one>(<k>: new <Key><T>, <make>: (<Bag>) -> <T>),   // .<one>(<new name>, make: (<b>) => …)
  <many>(<made>: [<Key><T>: (<Bag>) -> <T>]),          // .<many>([<new name>: (<b>) => …, …])
  <keep>((<Bag>) -> bool),                             // one field, no label: .<keep>((<b>) => …)
}

pub builder <B> { <step>: [<Step>] }

fn <apply>(<p>: <B>, <bag>: <Bag>) -> <Bag>? {
  var <out> = <bag>
  for <s> in <p>.<step> {
    match <s> {
      .<one>(<k>, <make>) => <out>[<k>] = <make>(<out>)      // <k> and <make> share their <T>
      .<many>(<made>) => {
        for (<k>, <f>) in <made> { <out>[<k>] = <f>(<out>) } // each entry keeps its own <T>
      }
      .<keep>(<test>) => { if !<test>(<out>) { return none } }
    }
  }
  return <out>
}

fn <namesMade>(<s>: <Step>) -> [<Key>] {                // a typed name goes where a <Key> goes
  return match <s> {
    .<one>(<k>) => [<k>]
    .<many>(<made>) => <made>.keys
    .<keep> => []
  }
}

fn <namesRead>(<s>: <Step>) -> [<Key>] {                // build time only: check calls it
  return match <s> {
    .<one>(<make>) => reads(<make>, <Key>)
    .<many>(<made>) => <made>.values.flatMap((<f>) => reads(<f>, <Key>))
    .<keep>(<test>) => reads(<test>, <Key>)
  }
}
```

Reading one entry by a name of any of the kind's types gives a `<Key>.Value?`: `if <bag>[<k>] != none { … }` tests it and narrows it to a `<Key>.Value`, and two such values order with `<` (a sort over any column). With a typed name in hand (`<k>: <Key><f64>`) the read is an `f64?`, and narrowing opens it as any optional.

## Programs

```
bench 1
use "<module file>.bench" { <B> }

pub let <program> = <B>()
  .<field>(<label>: <value>, …)
  .<field>(<new name>, <label>: <value>)
  .<field>(<name>)
```

- **[program.let]** **The Program's name is the name of its `let`.** The `let` needs no type (a Program's type is its chain's), and may have one.
- **[program.file]** One file may hold several Programs. A Program file may also hold top-level `let`s and functions that the chain uses. **One file holds a whole Program** — builder, state, `language` block, `ui` block and the `let` — every declaration `pub`, never `export` (A054 gives the fix):

  ```
  bench 1
  use view { Node, View }

  pub builder <B> {
    <field>: <T> = <default>,
  }

  pub record <State> {
    <field>: <T> = <default>,
  }

  pub language <B> {
    fn init(p: <B>) -> <State> { … }
    fn step(st: inout <State>, p: <B>, <input>: [<Rec> max <n>]) { … }
    fn text(st: <State>, p: <B>) -> String { … }
  }

  pub ui <B> {                                // optional: with no `ui` block the page shows the `text` hook ([ui.block])
    fn <view>(st: <State>, p: <B>, v: View) -> Node { … }
    control <input> = .<kind>(…)
  }

  pub let <name> = <B>()
    .<field>(<value>)
  ```
- **[program.no-kind-import]** A Program writes its names bare without importing their kinds: the place's type finds the kind (`[name.place]`). It imports only the builders and functions it names.

## Build time and run time

- **[time.build]** **Build time** is when the workbench is loaded. Every top-level `let` is computed then, once (`[lines.constants]`): any expression that uses no `var`, not only a literal. `check` runs then, and every `file` is read. There is no clock, no input and no randomness.
- **[time.run]** **Run time** is when the Program plays: `init` once, then `step`, `text`, the value outputs and every lambda, many times.
- **[time.frozen]** A builder value never changes once built: at run time `<p>` is a constant.
- **[time.capture]** **A lambda in a Program may use the file's top-level `let`s** (their values are copied in, so the lambda lowers to any target), **params and names, and nothing else.** It may call any function in scope (the module's `pub` functions it `use`s, the file's own, the core's); the limit is on what it captures, not on what it calls.
- **[time.capture-module]** The capture limit is a Program's alone: a lambda inside a module's own functions (a `filter` in `check`, a `map` in `step`) reads whatever is in scope there, as in any Bench function.
- **[time.pure]** **A lambda is pure.** It changes nothing: what it would change, it returns (the next particle, `none` to destroy one, a contribution to a total). A random number is passed to it as an argument. (The core already forbids a lambda assigning anything outside itself, `[fn.lambda]`; this says what follows for a module's slots.)

## Params

- **[param.unit]** **`param(<value>, in: <lo>...<hi>, unit: "<text>")` names what the number measures.** `unit:` is optional and a plain text literal: a non-text is refused as a mismatch, an interpolated text as a bad operand. It changes nothing the Program computes. Both pages show it after the slider's value field (`mm`, `lp/mm`), and a `///` doc above the `let` titles the slider: its first line is the label and the rest the tooltip.
- **[param.curve]** **`param(<value>, in: <lo>...<hi>, curve: .log)` makes its slider travel a curve.** `curve:` is optional and follows `in:` (with `unit:` in either order, each at most once); its members are `.linear` (the default) and `.log`, and any other word is refused as the call's wrong shape (A011). A range that spans decades, a distance from 150 to 1000000 mm, is out of reach of a linear slider; on a `.log` one equal travel is an equal ratio, so the whole range can be reached by hand. A `.log` param's literal bounds lie above zero (A036 otherwise). It changes nothing the Program computes, and the same word on a `.number` Control (`[control.kinds]`) is the same idea. On either page a `.log` param's range input travels 0 to 1000 along the curve, while its number field keeps the real range; **a value a drag writes is a readable number**: four significant digits on a log slider, five digits of the range on a linear one (a linear slider is continuous, so a value like 43.27 is not moved to a grid from the minimum), and a typed value is written as typed.
- **[param.make]** A param is a number a person can change while the Program plays, with a slider. `param(<value>, in: <lo>...<hi>)` makes one, at build time, as a top-level `let` in a Program file or as the argument of a `Param< <T> >` field.
- **[param.slider]** **A top-level param is a slider by itself**, named by its `let`: no builder field needs to list it, and the Program's lambdas use it by that name. **It is a slider on both pages**: a single Program's page draws a generated `params` view, after its other views, with a row for each top-level param of the entry file (the label is the `///` doc's first line, then the number field and the unit), and a workbench's page draws the same rows in `.params`. A drag writes the literal as the `param(…)`'s first argument in the text and puts it in force; its release is the one edit; a param whose literal cannot be written plays into the run instead: its row, `step` and the Program's own views follow the played value, for the views read the run's set params ([param.id]). A param whose `in:` bounds are not number literals draws its number field alone, with a tooltip saying why, and clamps nothing. A Program with no top-level param has no `params` view.
- **[param.type]** Its type is `Param<f64>` or `Param<int>`. `<param>.value` is its value now: read it in a lambda or in `step`.
- **[param.id]** A param is an id of a value the host owns, so a lambda that captures it reads the current value in the run, and a page's views read what the run reads when a played value cannot be written into the text ([param.slider]). A slider, a wire or the timeline changes it. Code never writes it: `<param>.value = <x>` is refused with a tip (A080); read it into a local to change a copy. **Two params in reach of one name are refused** (Ben, 2026-12-09, leaf SStwjC): a package module's private `let <name> = param(…)` and the entry's `let <name>` (or any two params a run would hold under one name) are a checker error naming both places, never a silent pick of the first.

## Checks and problems

```
union <Problem> { <case>(<field>: <T>, at: Site), <case> }
```

- **[check.list]** `fn check(p: <B>) -> [<Problem>]` finds everything wrong with a Program, at build time, beyond what the types already refuse. Return every problem it finds, not only the first. (`fails` stays the tool for the code `check` calls; `check` itself reports a list.)
- **[check.describe]** `fn describe(e: <Problem>) -> Report` says each problem in words. `Report` is a record the kit gives:
  `record Report { level: Level = .error, message: String, tip: String? = none, at: Site? = none }`, where `Level` is `.error` (the Program does not build) or `.warning` (it builds, and the warning is shown).
- **[check.site]** `site(<path>)` is where in the Program a value was written, for `at`: `<path>` is a path from a builder value, such as `site(<p>.<f>[<i>])` or `site(<p>.<f>[<n>].<field>)`. It is a path the checker can see, not a computed value, so it is refused on anything else. The path shapes: `[settle.site-paths]`.
- **[check.no-site]** A case needs an `at` field only if its problem has a place; a problem whose `Report` has no `at` is shown at the Program's `let`.
- **[check.at-copied]** **`describe` fills `at` itself**, from the case's own field (`Report(message: …, at: <at>)`): `Report` is a plain record, and the kit fills nothing.
- **[check.code]** The case's name is the problem's code: `wb help` finds it by that name. The letter-and-digits codes stay the kit's own.
- **[check.reads]** `reads(<f>, <Name>)` gives the names of kind `<Name>` that a function's body reads, in the order written, without running it. `<f>` is any function value a builder holds (a field, a map value, a case's field, or one taken out of them into a `let`), since each one is a lambda the Program wrote. `check` uses it to refuse a lambda that reads a name it cannot have yet, such as a column before the step that makes it.
- **[check.build-only]** *Superseded by `[decide.build-only-code]`, which is the rule:* only build-time code may call `reads` (and `site`): `check`, `describe`, a top-level `let`, and any function only they call.
- **[check.patterns]** In `describe`, a pattern names the fields it binds, in any order, and may leave some out: `.<case>(<field1>, <field2>) => …` (`[rec.pattern-binding]`).

## Files

- **[file.text]** `file <constant>: String = "<path>"` is the text of one of the package's files.
- **[file.json]** `file <constant>: <T> = "<path>.json"` is a JSON file decoded into the type `<T>` (records, lists, maps, strings, numbers, booleans; an optional field may be missing from the JSON). What `<T>` may hold: `[settle.file-types]`.
- **[file.glob]** `file <constant>: [String: <T>] = "<dir>/*.<ext>"` is every matching file, keyed by its file name without the extension: `"<dir>/<stem>.<ext>"` is under the key `"<stem>"`.
- **[file.missing]** A JSON key that is missing reads as `none` for an optional field and as the default for a field with one; missing anywhere else is a load error naming the file and the path. A value that does not decode into its type is a load error naming the same.
- **[file.bytes]** `file <constant>: Bytes = "<path>"` is the raw bytes of one of the package's files, whatever its extension and whatever bytes it holds (an image, a ROM, a CSV read as bytes). It is no glob: `[String: Bytes]` is refused. The host serves the file as bytes (`SourceProvider::data_file`), and the checker keeps them (`Checked::data_bytes`). The page's run job carries each file's bytes (`wb_abi::RunFile.bytes`; `RunFile.text()` reads them as text when they are UTF-8), so a package's picture reaches a page's run as the same bytes `wb` gives it, and a page saved with that picture holds it byte for byte (`crates/wb-cli/tests/it/bytes_file.rs`).
- **[file.constant]** A file is a constant, read once at build time: any function may read it, `check` included.

## The language block

```
pub language <B> {
  fn check(p: <B>) -> [<Problem>]
  fn describe(e: <Problem>) -> Report
  fn clock(p: <B>) -> Clock
  fn init(p: <B>) -> <State>
  fn step(st: inout <State>, p: <B>, <ports…>)
  fn text(st: <State>, p: <B>) -> String
}
```

- **[lang.root]** `language <B> { … }` names the root builder: a Program is a chain of `<B>`.
- **[lang.hooks]** **The block holds the hooks' bodies**, written as any function is, and they may call the module's other functions and read its constants and files. Only these six functions may go in the block, each with the shape above; a misspelled one is refused with the nearest, so a typo cannot quietly leave a hook out.
- **[lang.optional]** Each hook is optional, but `step` needs `init`. A language with none is a Program of data, as an FM patch is to a composer.

  ```
  pub language <B> {
    fn check(p: <B>) -> [<Problem>] {
      var <found>: [<Problem>] = []
      for (<i>, <x>) in p.<f>.indexed() {
        if <test> { <found>.push(.<case>(<field>: <x>.<field>, at: site(p.<f>[<i>]))) }
      }
      return <found>
    }
  }
  ```
- **[lang.state]** `<State>` is a record you declare: what the run remembers between steps and changes. `init` makes the first one, and its return type is the run's state. Constructing it omits every `out <port> = <path>` field (`[port.out-path]`: giving one is refused); a plain `out <port>: <T>` field is given like any other. A record from a library that you keep in the state can be made empty with `<Rec>()` when every one of its fields has a default, so a library meant for this gives them.
- **[lang.program-not-copied]** **What the Program says needs no copy in the state:** `text` gets `p`, and so do the views, which draw the state and the Program together (views are Bench). Keep in the state only what running changes.
- **[lang.clock]** `Clock` is `.tick(seconds: <n>)` (step at a fixed rate), `.frame` (step once per screen frame) or `.demand` (step only when an input arrives or a param changes). `.audio(rate: <int>, block: <int>)` steps once per block of samples the page plays; see "Audio out", below. **An edit of the Program's text keeps a clocked run's state** (`.tick`, `.frame`, `.audio`): the edited Program steps the state it had, so a hook that reads `p` sees the edit at the next step, and a copy `init` made does not change. A `.demand` run runs `init` again on each edit, as does one whose state record's type changed.
- **[lang.text]** `text` describes the run in a few lines, for a model reading the screen. **The hook and the view package's `text` node may share the name**: a file may `use view { …, text }` and hold a `text` hook at once — the kit calls the hook, and a bare `text(…)` a view writes reaches the imported node, so neither needs a rename.

## Ports: how a running Program talks to the page and to other packages

**[port.params]** The parameters of `step` after `st` and `p` are its ports, named by the parameter's name:

| Parameter | It is |
|---|---|
| **[port.events]** `<port>: [<Rec> max <n>]` | an **event input**: the records sent since the last step, in order, at most `<n>` per step, none lost |
| **[port.last]** `<port>: [<Rec> last <n>]` | an event input that keeps only the latest `<n>` records |
| **[port.union]** `<port>: [<Union> max <n>]` | **one parameter, a list of the union** (never a list per case): it makes **one event input per case**, each named by its case, delivered as one list in the order they were sent |
| **[port.case-max]** `<port>: [<Union> max <n>, <case> max <m>, ...]` | the same, where a named case also has **its own most per step**, `<m>`; `<n>` stays the total and stays required |
| **[port.value]** `<port>: <T>` or `<port>: <T> = <default>` | a **value input**, read now; with a default it need not be connected. A ranged type (`f64 in 1...24`) is a **refusal, not a clamp**: the host refuses a value outside the range, and holding a value to a range is the step's work |
| **[port.each]** `<port>: [<Name>: <T>]` or `<port>: [<Name>: <T>?]` | **a value input per declared name**: one value input for each `<Name>` the Program declares, read as `<port>[<n>]` (`[port.each-read]`) |
| **[port.each-events]** `<port>: [<Name>: [<Rec> max <n>]]` | **an event input per declared name**: one event input for each `<Name>` the Program declares, each with its own `max`; `last <n>` and a union item (`[port.union]`, `[port.case-max]`) work as on a plain event input |
| **[port.event-out]** `<port>: inout [<Rec> max <n>]` | an **event output**: it starts empty each step; push what you send |
| **[port.time]** `t: Time` | not a port: `t.now` and `t.dt`, in seconds |
| **[port.rng]** `rng: inout Rng` | not a port: random numbers, `rng.next()` in 0 ..< 1 |

- **[port.no-shared-order]** **Separate event inputs share no order.** Each parameter's list is in the order its own records were sent, but nothing says whether a record on `<port1>` came before one on `<port2>`. When the order across inputs matters (an edit and a reset sent together must not swap), declare one union with a case per input and take one list of it, `<port>: [<Union> max <n>]`: the kit then delivers every case in the one order they were sent.
- **[port.union-max]** In `[<Union> max <n>]`, `<n>` is the most records per step of all its cases together. Past it, the rest wait for the next step, in order (`[decide.event-overflow]`). With `<case> max <m>` entries (`[port.case-max]`), a record also waits when its own case already has `<m>` in this step.
- **Per-case limits** (`[port.case-max]`). In `[<Union> max <n>, <case> max <m>, ...]` each `<case> max <m>` limits one case of the union to `<m>` records a step, inside the same brackets as every Bench limit; a case it does not name is held only by the total. Each is refused unless the name is a case of the union, it is named once, `1 <= <m> <= <n>`, and `<m>` is a literal or a constant like `<n>`. `<case> max <m>` is written only in an event input's type (a `step` parameter that is a list of a union): a plain record list, a `last <n>` list, an event output, a value input and every other type refuse it, and `<n>` is still required. The limit belongs to the port, not the union, so another port or the state may use the same union with other limits or none (`[decide.event-overflow]`).
- **[port.out]** A **value output** is a field of the state marked `out`, and like any field it may have a default: `record <State> { out <port>: <T>, <field>: <T> }`. Whatever the field holds after a step is the output, and `init` gives its first value.
- **[port.out-path]** **An output that reads deeper** names a path in the state instead of holding a copy: `out <port> = <field>.<field>`, its type the path's.
- **[port.doc]** A `///` doc comment on a parameter, a field, an enum member or a union case is the port's description, shown to people.
- **[port.shape]** **Records on a port are matched by shape.** Two packages connect when the records have the same fields with the same types, whatever each package calls its record (`[settle.port-shape]`). Inside a module, a record is its name, as in the core.

### A port per declared name

Use it where a composer may feed one input from several sources (two parts of one package, a probe per rover): an input takes one wire, so give each source its own, one per name the Program declares. The composer declares a name in the Program for each source and wires each into its own input (WORKBENCH.md, `[wb.each-in]`).

```
name <Name>
pub builder <B> { <field>: [new <Name>], … }

fn step(st: inout <State>, p: <B>, <port>: [<Name>: <T>?], <port2>: [<Name>: [<Rec> max <n>]]) {
  for <n> in p.<field> {
    let <v> = <port>[<n>] ?? <fallback>                  // none when no wire feeds this one
    for <r> in <port2>[<n>] { … }
  }
}
```

- **[port.each-kind]** `<Name>` is a name kind of the module (`[name.kind]`), not one read from a data file (`[dataname.kind]`): the names are the Program's. A Program that declares no `<Name>` has no such input. Every input has the port's type and the port's `///` description.
- **[port.each-read]** **Reading never fails:** `<port>[<n>]` with `<n>: <Name>` gives a `<T>` (`<T>?` for the optional form, and a list for the event form, empty when nothing was sent), as `[name.read]` reads a builder field. A loop over the port gives every declared name, in the order the Program declared them.
- **[port.each-required]** **In `[<Name>: <T>]`, every input must be wired**, as a value input with no default is (`[settle.port-default]`): one unwired name is refused, naming it. In `[<Name>: <T>?]`, an unwired one reads `none`, so the step gives the fallback. A value input per name takes no default of its own: write `<T>?` and the fallback in `step`. An event input per name is never required.
- **[port.each-family]** It counts as one port for `[settle.port-names]` and as one parameter of `step`. A value output or an event output per declared name is not in this stage (`[later.list]`).

## Frames: units and spaces on ports

**Two packages that measure in different units still connect.** A module declares the frames its ports measure in, and tags a port's numbers with them; the workbench file relates one package's frames to another's, and the kit converts every tagged value that crosses a wire (WORKBENCH.md, "Frames and edges"). The kit's `units` package declares common units, so two packages that both measure in its units need no edge at all.

```
use units { <unit> }

/// <what the axes are and where the origin is>
frame <F>: <dims>
type <Alias> = f64 @ <unit>

record <Rec> { <field>: point2 @ <F>, <field2>: <Alias> }
record <State> { out <port>: vec2 @ <F>/s, … }

fn step(st: inout <State>, p: <B>, <port2>: [<Rec> max <n>], <port3>: f64 @ <unit> = <default>) { … }
```

- **[frame.decl]** **`frame <F>: <dims>` declares a frame**: a space with an origin and `<dims>` axes, 1, 2 or 3. **`frame <F>: <dims> in <unit>` says all its axes are measured in one unit** (`<unit>` is a unit this module declares, `frame <U>: unit`, or imports from `units`, as `in mm` or `in units.mm`; a name that is no unit in scope is refused with the nearest): a view drawn in such a frame fits its box uniformly (`[land.units]`), and any frame without `in` stretches per axis. The two `in`s stay apart: after `unit` it is a scale (`[frame.unit]`), after the axes it names the unit. `in <unit>` is the fit's only input: the `///` doc comment still states the unit, the origin and the axes for a composer, and nothing checks that the two agree. **The origin is part of the frame's meaning**: a composer relates two frames by a scale and the place of one origin in the other (`[wb.edge]`), and reads both from the declarations alone, so **every frame's `///` doc comment states its unit, its origin and its axes** (`/// <unit>, from <origin>; <axis> toward <direction>`). It is a top-level declaration, `pub` or `export` as any other (`[pkg.export]`), imported with `use` like a type. **A frame may not take the name of a unit its module imports** from the kit's `units` package (refused, naming the `use`): `<part>.frame.<frame>` has no qualifier, so one spelling must name one frame, and a frame of the package's own spelled like a shared unit would read as that unit (`[frame.nominal]`).
- **[frame.unit]** **`frame <F>: unit` declares a unit**: a scale with no origin and no number of axes of its own. **`frame <F>: unit in <G>(scale: <n>)`** declares a unit of which 1 is `<n>` of `<G>`, a unit of the same module; `<n>` is a positive number literal or constant. Two units that reach one base unit through `in` are related by the product of the scales on the way, so no workbench writes an edge between them (`[wb.units]`). Only units take `in`; a frame's relation to another is the workbench's `.edge`. A unit a package declares is its own, like any frame (`[frame.nominal]`); only a unit imported from the kit's `units` package is shared, and a package that imports one may not declare a frame or unit of the same name (`[frame.decl]`).
- **[frame.nominal]** **A frame is its module's**, as a name kind is (`[pkg.kinds-nominal]`): two packages that each declare `frame <F>` declare two frames, related only by an edge. Two packages that both `use units { <unit> }` share that one unit.
- **[frame.tag]** **`<T> @ <F>` tags a number type with a frame.** What may be tagged, by kind (as the retired JS seam module's kinds):

  | Written | Kind | Converts by |
  |---|---|---|
  | `f64 @ <F>` | a quantity: a length, a duration | the scale's one magnitude |
  | `point1 @ <F>`, `point2 @ <F>`, `point3 @ <F>` | a position | scale and offset |
  | `vec2 @ <F>`, `vec3 @ <F>` | a displacement | scale alone |
  | `f64 @ <F>/s`, `vec2 @ <F>/s`, `vec3 @ <F>/s` | a rate per second | as its quantity or vector |

  A point's dims are its frame's: `point2 @ <F>` needs a 2-axis `<F>`, and a vector's the same. **A unit tags a quantity, a vector or a rate, never a point**, since a position needs an origin; write a frame for it. `/s` is literal: a rate is per second only, and `s` there needs no `use`. `?` after a tagged type covers the whole of it, as after a range (`[settle.range-anywhere]`).
- **[frame.tag-where]** **A tag is written only on a port's type**: a `step` port parameter (`[port.params]`), a state's `out` field (`[port.out]`), a field of a record that a port carries, directly, nested, or through an `out <port> = <path>` (`[port.out-path]`), and an alias (`type <Alias> = f64 @ <unit>`), which keeps it in one place. A tag anywhere else (a local, a `let`, a function's parameter or return, a record no port carries) is refused, with a fix-it that deletes it.
- **[frame.erased]** **Inside module code a tag is erased**: `f64 @ <F>` is an `f64`, `vec2 @ <F>` a `vec2`, and so for every type above, for arithmetic, assignment and calls. A point type is its vector: `point1` is an `f64`, `point2` a `vec2`, `point3` a `vec3`; `point<n>` is written only with a tag. So the core gains no unit algebra: nothing inside a module checks that meters are added to meters.
- **[frame.ports]** **Tags are compared only on ports**, by the composition, never by the checker's type rules: they are part of a port's shape (`[settle.port-shape]`), and a wire between two tagged fields converts along the frames' path, while a tagged field into an untagged one is refused, with a fix-it (`[wb.untagged]`). Two untagged ports connect as they always have.
- **[frame.extent]** A frame's extent (its smallest and largest point, which stacks of views and the edge words `fit` and `stretch` read) comes from the views: a `ui` block's `frame <F>(st: <State>, p: <B>) -> Extent` entry gives it from the state and the Program ([VIEWS.md](VIEWS.md), `[ui.frame]`, `[land.extent]`).

## GPU functions

This section is the spec text for `gpu` functions. **The one binding rule is `[decide.gpu]`** (below); the `[gpu.<name>]` entries here keep their ids in plain brackets, and their tests cite their R and Y codes. What the tools do not check is listed at the end. The `surface` node that shows a `gpu` function in a view is in [VIEWS.md](VIEWS.md), "A GPU surface".

[gpu.serves] **A `gpu` function computes one value per pixel on the GPU**, and every rule here serves workbenches beyond the founding fields textures: **Lens Bench's per-pixel view** (a test chart seen through the lens, each pixel's ray traced through the surfaces, a `[<Surface> max <n>]` the view captures) and **a plot** of a function of two variables drawn as color bands, with sliders. The kit names none of their words.

- [gpu.word] **`gpu` before a function type says the function must run on a GPU**: `gpu (<P>) -> <R>`. It is written wherever a function type is: a builder field (`<f>: gpu (<P>) -> <R>`, `[builder.lambda]`), a record's or a union case's field, a function's parameter, and a lambda's type in a local `let`. An optional one is `(gpu (<P>) -> <R>)?` (`[builder.optional]`). `gpu` is a word only before a function type (`[settle.mod-words]`).
- [gpu.flow] **A `gpu` function goes where a plain one is wanted**, since it runs on the CPU too, with the same results. **The other way, a function that goes into a `gpu` place is checked there**: each lambda written for the place, and each named function passed by name, is held to the rules below, with every function it calls, however deep. The place says where the function runs, never the function: there is no `gpu fn` and no `gpu (<x>) => …`.
- [gpu.where] **The check runs after the checker, where the render check runs** (VIEWS.md `[render.check]`): `wb check` lists each refusal with its R code (below), at the operation that leaves the subset, and the chain of calls that reached it (`via <f>, <g>`). A call into a kit package's function that no shader can run (`roots`) is one refusal at the call, naming the function and what its code needs, not a finding per line of the package. A refused function is refused whole: there is no partial shader and no CPU fallback. The GPU agrees within a stated tolerance, or the program is refused.

### What a `gpu` function may hold

- [gpu.types] **Its types:** `f32`, `int`, `u32`, `bool`, `vec2f`, `vec3f` and `vec4f` (`[decide.vectors-f32]`); records, tuples, enums, optionals and unions built from these, as long as no type contains itself; and lists with a `max`, `[<T> max <n>]`. **Refused:** `f64` and `vec2` to `vec4` (R001, but see `[gpu.f64]`); `String`, `Char`, maps, sets, `Bytes` (but see below for `Picture`), a list with no `max`, a type that contains itself (`[values.recursive-types]`), `u8`, `u16`, `i16`, and failure (`fails`, `try`) (R002). **A `host.Picture` capture is admitted** (`[host.picture]`): it becomes one RGBA8 texture and two `int` uniforms (its width and height), and a `gpu` function reads it only through the kit's `shade.texel(<picture>, <i>, <j>) -> vec4f` (a texture fetch; the indices are held to the edge and an empty picture reads zero) or `shade.sample`, plain Bench over four `texel`s. The call is recognized by the declaration in the kit's `shade` package, not by name, so a user function called `texel` is ordinary Bench. `<picture>.rgba[<i>]` read directly stays R002. A picture is at most 2048 by 2048 with `rgba` exactly `width * height * 4` long, held when the surface is drawn: a picture past that draws nothing and the surface says why (an empty picture, a side of 0 and no bytes, is no finding and reads zero). A shader may read at most 16 pictures (R012).
- [gpu.literals] **A number literal takes its place's type** (`[num.literal-place]`): with an `f32` `<x>`, `<x> * 0.5` is all `f32`. A literal with no place is an `f64`, so `let <k> = 0.5` is R001; its fix gives the type, `let <k>: f32 = 0.5`.
- [gpu.f64] **An `f64` is refused (R001) unless it is narrowed where it is read**, with no `f64` arithmetic before it:
  - `f32(<param>.value)` of a top-level `Param<f64>` the function captures (`[param.type]`): the host narrows it as it sets the uniform, so a slider changes the uniform and never the shader;
  - `f32(<k>)` of an `f64` known at build time: a literal, `pi`, or a top-level `let` (`[time.build]`), rounded once (`[decide.conversions]`).

  Every other `f64` (a sum, a local, a parameter, a return, a field of something captured) is R001: its meaning is in its precision, and a GPU has no `f64`. Compute in `f32` from the start. A `Param<int>`'s `.value` is an `int`, and goes in as it is.
- [gpu.control] **Its control:** `if`, `match`, `for` over a range, over a list with a `max` or over its `.indexed()`, `break`, `continue`, `return`, and calls of functions that keep the same rules. **Refused:** `while` (R002); a call that comes back to itself, directly or through others (R004); a core function with no GPU form (R003, which names it: the text and list functions, other than `.count`, an index and `.indexed()` in a `for`). Every function of `[num.math-fns]` and `[vec.basics]` has a GPU form.
- [gpu.loop-bound] **A loop's count is known when the shader is made**: a range whose bounds are each a constant, a value of a ranged type (`int in <lo>...<hi>`) or, for the end, `<xs>.count` of a list with a `max`; and a `for` over a list with a `max`. A GPU has no step budget to stop a loop that runs on (`[decide.budgets]`), so a count with no known bound is refused (R002), and the fix clamps it: `let <n>: int in <lo>...<hi> = <count>.clamped()`, then `for <i> in 0 ..< <n>`.

### Traps

- [gpu.traps] **Nothing that stops a run on the CPU may run on, wrapped or clamped, on the GPU.** Each operation that can trap (`[decide.trap-names]`) is refused (R007) unless the check proves it cannot (`[gpu.proven]`), and the refusal names the way out:

  | Operation | Traps | Write instead |
  |---|---|---|
  | `+`, `-`, `*` on integers, `+=`, `-=`, `*=` | `overflow` | `+%`, `-%`, `*%` (`[num.wrap-sat-bits]`); `<x> = <x> +% <n>` for `<x> += <n>`. `+\|` and `-\|` never trap |
  | unary `-` and `abs` on an integer | `overflow`, at the least `int` | `0 -% <x>`; `if <x> < 0 { 0 -% <x> } else { <x> }` |
  | `/` and `%` on integers | `division-by-zero`, `overflow` | a constant divisor that is not 0 (nor -1 on `int`) |
  | `**` on integers | `negative-exponent`, `overflow` | `*%` in a loop, or `pow` on floats |
  | `<xs>[<i>]`, `<v>[<i>]`, a store through one | `index` | `for <i> in 0 ..< <xs>.count`, `for (<i>, <x>) in <xs>.indexed()` or `for <x> in <xs>`; `.x` to `.w` on a vector |
  | `int(<x>)`, `u32(<x>)` of a float; a narrowing integer conversion | `conversion` | floor, clamp, convert (`[gpu.whole]`); a mask (`[gpu.proven]`) |
  | `push` and `+` on a list with a `max` | `capacity` | build the list before the shader, and capture it |

  Float arithmetic never traps (`[settle.float-edges]`). Float `%` is refused (R006), since GLSL has no exact form of Bench's truncating remainder: write `pmod` or `fract` (the `shade` package, below).
- [gpu.proven] **What the check proves**, so the operation is accepted as written:
  - `<xs>[<i>]` inside `for <i> in 0 ..< <xs>.count` or `for (<i>, <x>) in <xs>.indexed()`, where the loop's body does not change `<xs>`;
  - `<v>[<k>]` on a vector, with `<k>` a constant in range;
  - integer `/` and `%` by a constant that is not 0, and not -1 on an `int`, when the dividend is a `u32` or an `int` known to be 0 or more (and the divisor positive);
  - integer arithmetic on ranged values (`int in <lo>...<hi>`) whose result's interval fits the type;
  - `<n> & <mask>` with a constant `<mask>` of 0 or more is in `0...<mask>`, so `u32(<n> & <mask>)` and `int(<h> & <mask>)` fit;
  - a float made whole and held to a range, then converted (`[gpu.whole]`).
- [gpu.whole] **A float becomes an integer in three steps: floor, clamp, convert.** `int(<x>)` traps unless `<x>` is whole and fits (`[num.convert]`); the check accepts it when both are true by construction:

  ```
  let <cell>: f32 in <lo>...<hi> = floor(<x>).clamped()
  let <i> = int(<cell>)
  ```

  `floor` may be `ceil`, `trunc` or a `round…` (`[num.round]`). `<lo>` and `<hi>` are whole and fit the target type. `.clamped()` holds the value to the `let`'s range (`[range.into]`) and gives `<lo>` for `nan` (`[settle.clamped]`), so no input traps. Clamping first and rounding second is accepted too: `int(floor(<c>))` with `<c>: f32 in <lo>...<hi>`. `u32(<x>)` takes the same steps, with `<lo>` at least 0. **A float coordinate to a cell index for a hash**, which may be negative, is the same steps and then a mask (`[gpu.proven]`):

  ```
  let <q>: f32 in -<n>...<n> = floor(<x> / <size>).clamped()
  let <col> = int(<q>)                // whole, in -<n>...<n>
  let <word> = u32(<col> & <mask>)    // a negative <col> wraps into 0...<mask>
  ```

  `<n>` is the most cells across the picture will ever hold, `<mask>` is `0xffff` or the like, and cells whose indexes differ by a multiple of `<mask> + 1` share a word. The `shading` package's `clamp` is no proof: it passes `nan` through (`[num.minmax]`).

### Captures and uniforms

- [gpu.uniforms] **What a `gpu` function captures is a uniform**: a value the shader reads and the host sets before each draw. In a Program's lambda, that is a top-level `let` or param (`[time.capture]`); in a view's lambda, the view's locals. The function's own parameters are the pixel's inputs (VIEWS.md `[gpu.pixel]`). A changed uniform redraws the picture without a new shader. A captured record or list is a uniform struct or array.
- [gpu.capture-whole] **A lambda captures whole variables** (`[decide.capture]`): one that reads `<st>.<field>` captures all of `<st>`, and a state that holds a `String` or an `f64` is refused. Read what the shader needs into a `let` first, as `f32`: `let <k> = f32(<st>.<field>)`, and use `<k>` in the lambda.
- [gpu.uniform-limit] **The captures fit the GPU's uniform space**: a fragment shader is promised 224 slots of four numbers each (GLSL ES 3.00). Past it is R008, except for a captured list: a `[<T> max <n>]` capture that would pass the limit is held in a data texture instead, largest first and only as many as it takes. Such a list is read by `<xs>.count`, `<xs>[<i>]` in a loop that bounds it and `for <x> in <xs>`, where it is captured or in a function it is passed to (a parameter of the same `max` or a larger one); returning, binding or storing the whole list is R002, as is a function called with a list in a data texture at one call and a plain list at another. R008 remains for what cannot move and for a list too large for a 2048 by 2048 texture.

### Results

- [gpu.agree] **A `gpu` function's result agrees with the CPU's within 1e-3 per component**, or the kit is wrong. The IR interpreter is the reference. Bench's math gives one result on every CPU (`[num.math-bits]`); a GPU uses its own `sin` and `pow`, held to that tolerance. Where GLSL leaves undefined what Bench defines (`pow` of a negative base, `sqrt` of a negative number, `asin` or `acos` past 1, `atan2(0, 0)`, a shift past the width, `[decide.shift]`), the shader computes Bench's answer. `nan` is best effort: a GPU may lose it.

### Codes

| Code | Refuses |
|---|---|
| R001 | an `f64` the function depends on, other than `[gpu.f64]`'s narrowed reads |
| R002 | a type or statement with no GPU form (`[gpu.types]`, `while`), or a loop with no known count (`[gpu.loop-bound]`) |
| R003 | a core function with no GPU form |
| R004 | a call that comes back to itself |
| R006 | float `%` |
| R007 | an operation that can trap, not proven safe (`[gpu.traps]`); the fix names the way out |
| R008 | captures past the uniform space (`[gpu.uniform-limit]`) |
| R010 | **a warning**: a need the target *emulates* (runs in software, slowly). Names the need, its first cause, the call chain, that it runs slowly on that target and the measured cost where the profile has one (`esp32-c3`: an `f64` operation about 100 to 904 instructions) |
| R011 | a Program whose run needs more linear memory, before it computes anything, than the target's hard memory limit (`[gpu.limits]`); names both figures |
| R012 | more textures (`Picture` captures) in one `gpu` function than a fragment shader has texture units for, 16 (`[gpu.types]`) |
| R009 | a function value the check cannot follow to its definition (a local, a call's result, a generic function), a lambda that captures a function, or one that did not lower: pass the lambda or a named function straight to the place |

R005 is retired (the retired JS lir module's "a uniform the program does not declare"); its number stays taken.

The codes are profile-neutral: R001 is "this target has no `f64`", whichever target. R003 and R008 are the GPU backend's refusals (a core function with no GLSL form, a limit on uniform rows), found by lowering, and stay the `gpu` target's own.

### Profiles and `--target`

- [gpu.profiles] **A target profile is data the kit holds**: a name, the needs the target *supplies*, the needs it *emulates*, and a tip for each need it lacks (`bench_ir::profile`). Needs are inferred from the code, summed through every call (`bench_ir::needs`: `f32` (any float at all), `f64`, `heap`, `text`, `loop`, `recursion`, `trap`, `fail`, `small-int`, `wide-int`, `float-rem`, `saturating`), never written by a package. The kit has three profiles: **`full`** (the page, wasm and the C engine) supplies every need; **`gpu`** supplies only `f32`; **`esp32-c3`** (an ESP32-C3 running the C export under ESP-IDF) supplies every need but `f32`, `f64` and `wide-int`, which it emulates (it has no float unit, and a 64-bit integer operation is several 32-bit ones), each with its measured cost, and limits memory and the stack (`[gpu.limits]`). A package cannot define one. The `gpu` slot check above is the profile check run with `gpu` on each function value in a `gpu` place; its messages say "A `gpu` function cannot use …".
- [gpu.target] **`wb check <file> --target <profile>`** runs the same check over what each part's Program runs: its `clock`, `init`, `step` and `text` hooks and everything they call. Its views are UI, and its `check` and `describe` run at build time on the host that builds it, so none of these count. A need the profile lacks is an error with the codes above (the cause's span, the call chain and the profile's tip); one it emulates is the warning R010. `--target` may be given again for another profile; an unknown name is a usage error that lists the known ones. A package's manifest `targets` (`[pkg.targets]`) runs the same check with no flag. **`wb bench check <file> --target <profile>`** runs the same check over a Program file's one Program (a file that holds no Program, or more than one, is a usage error); the esp32 export (`wb export c --platform esp32-c3`) runs it before it writes, and refuses what it refuses.
- [gpu.needs-line] **`wb check` prints `needs: <need>, …` (or `needs: none`) beside `uses: …`** for each workbench: the union of what its parts' hooks ask of their target, whether or not a target is asked for (`--json`: `needs: {<workbench>: […]}`). A workbench whose needs could not be found (a part's hooks did not lower: the text line says `needs: unknown (<why>)`) carries `null` under its name, not `[]`: an empty list would say it needs nothing.
- [gpu.limits] **A profile may state limits: quantities a run must fit (hard) or that are only reported.** A **memory** limit is the linear memory a run may have in one block; a **stack** model is the bytes a run takes before its first call and per call deep, against the stack the platform gives. For each part and each `--target` (or promised) profile with limits, `wb check` prints `target <profile>, part <part>: memory at least <n> of <limit> bytes, stack about <s> of <stack> bytes at depth <d>` (`--json`: `limits: {<workbench>: [{target, part, memory, memoryLimit, stack, stackLimit, depth}]}`). *Memory at least* is what a run holds once it has opened, read off the lowering with nothing run: the null guard and run block, the constants image, the session's chunk (the state's home and a spare, the Program's home, every hook's argument and result areas) and the allocator's first chunk (a Program's value holds its name, a `String`, so every Program allocates once). A list's items are a heap block whatever its `max`, so what the run takes beyond that depends on the run, and is not refused. Past a **hard** memory limit the check refuses with R011. The stack is a report: the depth budget (372 by default) times the profile's bytes a frame, measured for small functions, so an estimate. `esp32-c3`'s memory limit is 155,648 bytes, hard (the app's largest free block once a 32 KB task stack exists); its stack is 288 bytes plus 16 a frame against a 32 KB task, a report; code runs from flash and is not counted (project/2026-12-10-esp32-c3-spike-findings.md). A region's chunk is at least 4 KB on every engine (`bench_lir::region::MIN_CHUNK`), so a small Program needs a few kilobytes.

### The `shade` package

`use shade { <function>, … }` (built in, so no `packages/` folder is needed: `[wb.kit-package]`) gives the helpers shaders want and Bench's core lacks. They are Bench (`bench/packages/shade/shade.bench`, each with a doc comment), so they give the same bits on bench-eval, the IR interpreter and the GPU path's reference, and any language may use them, `gpu` or not. There is no overloading and a generic function cannot do arithmetic (`[gen.opaque]`), so each comes once per type: the bare name takes `f32`, and the name with `2`, `3` or `4` takes `vec2f`, `vec3f` or `vec4f`, each component alone, with the other arguments `f32` (`pmod2(<p>, 10.0)`). `mix` is the core's, on floats and vectors alike (`[vec.basics]`, `[decide.vectors]`), so the package has none.

| Function | Gives |
|---|---|
| `fract(<x>: f32) -> f32` | `<x> - floor(<x>)` |
| `clamp(<x>: f32, <lo>: f32, <hi>: f32) -> f32` | `min(max(<x>, <lo>), <hi>)`: `nan` stays `nan` |
| `smoothstep(<e0>: f32, <e1>: f32, <x>: f32) -> f32` | 0 at or below `<e0>`, 1 at or above `<e1>`, a smooth Hermite step between |
| `pmod(<x>: f32, <n>: f32) -> f32` | the floored remainder, `<x> - <n> * floor(<x> / <n>)`, with `<n>`'s sign |
| `fract2`, `clamp2`, `smoothstep2`, `pmod2` (and `3`, `4`) | the same on each component of a `vec2f` (`vec3f`, `vec4f`); `<lo>`, `<hi>`, `<n>` and the edges stay `f32` |
| `ihash(<x>: u32, <y>: u32, <seed>: u32) -> f32` | the book's integer hash of a lattice cell, `u32` code with `*%`, `^` and `>>`, in 0 ... 1: bit for bit what fields' `ihash` gives (1,356 recorded inputs, `scripts/parity/ihash.js`) |
| `vnoise(<p>: vec2f, <seed>: int) -> f32` | value noise: the hashes of `<p>`'s cell corners, smoothly mixed |
| `fbm(<p>: vec2f, <seed>: int) -> f32` | five octaves of `vnoise`, gain 0.5, lacunarity 2.02, each turned half a radian |

### What does not check yet

What the tools do not hold:

- **Built:** records, tuples, enums, unions, optionals and lists with a `max` lower; their R002 refusals are a type that contains itself, a list with no `max`, `==` on an aggregate, a store into a list item and a `match` on a `Char` or string.
- **The proofs `[gpu.proven]` and `[gpu.whole]` admit, with these limits:** integer `/` and `%` by a constant are admitted only for an unsigned dividend, or a signed one known to be 0 or more with a positive divisor (GLSL's rounding of a negative operand is not Bench's); `int(floor(<c>))` with `<c>` a *parameter* typed `f32 in <lo>...<hi>` is not seen (the IR keeps no range on a parameter: write `floor(<x>).clamped()` into a `let`); a list's `<xs>[<i>]` is admitted only as the counter of `for <i> in <a> ..< <xs>.count` (with `<a>` 0 or more) or the index of `for (<i>, <x>) in <xs>.indexed()`, with `<xs>`, `<i>` never stored to or rebound (a bound by the list's `max` alone is not enough, since Bench traps past the count); the alias conversion `<Alias>(<x>)` does not lower to the IR yet; `[gpu.loop-bound]` is not checked. `f32 in <lo>...<hi>` parses and checks (its bounds are exact in an `f32`: A055), and `.clamped()` lowers to the IR and the GPU.
- **Not supported:** textures other than a `host.Picture` capture's RGBA8 one and the data texture a list capture past R008 becomes (no float textures, no hardware filtering or sampler state: a filter is Bench arithmetic over `texel`), a pass that reads the last pass's picture (an `accumulate` surface is the mean of independent passes, VIEWS.md `[gpu.accumulate]`), WGSL and compute, a uniform buffer past R008, and `u8`, `u16` and `i16`.

## Audio out

```
pub builder <B> { <rate field>: int in 8000...96000 = <rate>, … }

pub language <B> {
  fn clock(p: <B>) -> Clock { return .audio(rate: p.<rate field>, block: <block>) }
  fn init(p: <B>) -> <State> { … }
  fn step(st: inout <State>, p: <B>, <port>: inout Stereo, <input>: [<Rec> max <n>], t: Time) {
    for <r> in <input> { <start or stop a voice> }
    for <i> in 0 ..< <port>.left.count {
      let <s> = <next sample of the voices>(st, p)
      <port>.left[<i>] = f32(<s>)
      <port>.right[<i>] = f32(<s>)
    }
  }
}
```

**What is built.** For one Program run alone: `.audio(rate:, block:)` is a case of `Clock` and `Mono` and `Stereo` are kit types; the checker refuses a second audio output and an audio output in a language with no `clock` hook (A072, A067); the run steps once per block on the block grid, reads the output as f32 blocks, stops at a block of the wrong length (N025) and refuses a clock and an output that do not pair, or a rate or block out of range (N006); the page's `web/audio.js` plays the blocks through an AudioWorklet (`blob:` then `data:`, or the reverse from `file://`; scheduled buffers if both are refused), started on the page's first gesture, and the status line says `T <s> s, <n> underruns`. A composed run plays the sound of its first audio part (`[wb.audio]`), paced by the device's pulls as a Program's is. **Not built**: a Program with sound but no `ui` (the page opens a Program through its views), **the ring as a workbench's own ask** (`[audio.ring]`: today a person sets it as the page's `?audio-ring=<ms>`, the default is 8192 samples at 48 kHz; the design for a clock that carries it is [the DMG audio design](../project/2026-12-15-dmg-audio-design.md)), and `[audio.views]`' option (b).

- [audio.serves] **A part makes sound by filling a block of samples at each step**, and the page plays the blocks. Every rule here serves **the FM synth** (voices played from keys, an on-screen keyboard and MIDI, heard as they are played, with knobs that change the sound while it plays) and any other package that makes sound: a sequencer, a physical model, a sonification of a run. The kit names none of their words: the port, the rate, the block and every input are the package's.
- [audio.clock] **An audio clock is the case `.audio(rate: <int>, block: <int>)` of `Clock`**, returned by the language's `clock(p)` hook (`[lang.clock]`). `rate` is samples per second per channel, `int in 8000...96000` (the range every Web Audio browser must take); `block` is the samples one step makes, `int in 16...4096`. Both may come from the Program (`p.<field>`), so a Program can say its own rate. A value outside its range stops the run before it starts, as a bad `.tick` does (`[decide.default-clock]`). **Choose the block by what it trades**: each step costs a call, a state hash and a log entry, so a small block costs more per second; and an input lands at a step (`[audio.inputs]`), so a large block delays a key by up to one block. A block of 128 to 512 is a fair start; 128 is one Web Audio render quantum, and 512 is a common choice.
- [audio.output] **The output is an `inout` parameter of `step` of the kit type `Mono` or `Stereo`**: `record Mono { samples: [f32] }`, `record Stereo { left: [f32], right: [f32] }`. Like an event output (`[port.event-out]`) it is a port named by its parameter and it starts fresh at each step: **each list holds `block` zeros** (silence), and the step writes its samples by index, `<port>.samples[<i>] = <s>` (a `Stereo`'s are `<port>.left[<i>] = <s>` and `<port>.right[<i>] = <s>`), with `<s>` an `f32` (`f32(<x>)` of a computed `f64`, `[decide.conversions]`); a loop over a block is `for <i> in 0 ..< <port>.samples.count`, which is `block` (`[audio.block]`). **The port's name is the package's, as any port's is** (`[settle.port-names]`): `<port>` is whatever the parameter is called, and a workbench reaches it as `<part>.out.<port>` (WORKBENCH.md `[wb.handles]`, `[wb.audio]`). `Mono` and `Stereo` are the kit's, named as `Time` is and never declared. The page plays a sample of 1.0 at full scale: a value past -1 to 1 clips at the device, not in the kit, and is the package's to avoid (a gain, a limiter). `nan` and `inf` play as 0 and are counted beside underruns (`[audio.underrun]`). **It is not state**: it is neither hashed nor kept, so a view cannot draw it; a step that wants a level meter or a waveform drawn keeps a peak or a short history in the state.
- [audio.pair] **An audio clock and an audio output go together**: a language with an audio output returns `.audio` from its `clock` hook, and a language whose `clock` returns `.audio` has exactly one audio output. The checker refuses what it can see: a second audio output, and an audio output in a language with no `clock` hook. What only the run sees, a `clock` that returns `.audio` with no audio output or another case with one, stops the run before it starts (N006, a clock that is not one). More than two channels wait.
- [audio.block] **A step must leave each list exactly `block` long**: writing by index keeps it so, and `push`, `+` or an assignment of another length makes it wrong. A block of the wrong length stops the run at that step, with the next free N code (N025 today), naming the port and both lengths. Nothing is padded or cut (`[control.refused]`'s rule: checked, never clamped).
- [audio.time] **T advances by blocks, exactly.** An audio part steps at every multiple of `block / rate` seconds from 0, as a `.tick(seconds: <block / rate>)` part does (a rational, so the time is exact: `[wb.part-clock]`'s "simple fraction" always holds). `t.dt` is `block / rate` and `t.now` the step's index times it. **T is samples made divided by the rate**, never a wall clock: one second of T is `rate` samples, however fast the machine ran them and however the device's clock drifts from the page's. A rebuild to another rate or block starts the new grid where the old one stood (at the samples made), not at a multiple of the new period. In a headless run (`wb bench play`, `wb play`) the steps are the same instants.
- [audio.pull] **In the page, the device paces the run.** The run renders in the run worker; the page feeds an AudioWorklet through a ring of samples (a SharedArrayBuffer is not available, so the ring is messages, not shared memory). Whenever the ring holds less than its depth (`[audio.ring]`), the run steps the next block and sends it; when the ring is full it waits. So **the device decides when an instant runs, never which instants exist**: the grid is fixed by `block / rate`, and no frame or pull is logged. The page asks for an AudioContext at the Program's own rate, so the browser resamples to the device and the run never sees the device's rate; a rebuild that changes the rate or the channels opens the context again (a short gap), and one that changes only the block does not. **The AudioWorklet is the page's path in both places it runs**: its module loads from a `blob:` URL in a published artifact and from a `data:` URL from `file://` (each refuses the other form), so the page tries both; scheduled buffers are the last resort, for a browser that refuses both. The page's worklet is kit code: no package code runs in JavaScript, and the samples are Bench's.
- [audio.ring] **The ring's depth is one dial for latency and for glitches**, and it is the page's setting, never the package's: a key is heard about 48 to 53 ms after its press at a depth of 2048 samples and 171 to 182 ms at 8192 (at 48 kHz, in WebKit, from `file://` and in a published artifact alike), plus the device's own output latency (5 to 21 ms measured). A 100 ms stall of the page's main thread underran the 2048 ring and not the 8192 one. **The default is 8192 samples at 48 kHz, about 170 ms, held as a time** (so the same latency at any rate), and at least two blocks; a person who plays live lowers it on a quiet machine, by opening the page as `page.html?audio-ring=<ms>` (built: 25 to 60 ms measured, below). Measured in Brave 159 (Chromium, 2026-12-15, [the DMG audio design](../project/2026-12-15-dmg-audio-design.md)): a key to sound is about 170 ms at the default, 65 ms at 60 ms, 45 ms at 40 ms and 40 ms at 25 ms (the floor is two blocks); a 100 ms stall of the page's main thread underran the shorter rings and not the default there too, so Chromium and WebKit agree. Anything the run worker does between blocks for longer than the ring's depth (a rebuild after an edit, an action's slice, VIEWS.md `[action.slices]`) is heard as a gap.
- [audio.inputs] **Inputs reach a step as they do on any clock, stamped at the next block the run has not made.** MIDI already reaches a Program as records: a `.triggers` Control with `midi: .(channel: <n>)` sends `{ index, on, velocity }` records to its Event input, and a `.number` Control with `midi: .(cc: <n>)` sends its scaled value (VIEWS.md `[control.kinds]`, `[control.devices]`); keys and on-screen Controls send the same records. The page forwards each device's raw bytes with its time; the run worker stamps every input (a record, a param, a value) at the first instant on the grid it has not yet run, so the next block made hears it (wb-run's rule that a stamp follows the last instant run). The device's own timestamp orders inputs and is not their stamp. So **a key is heard about one ring depth after its press**, give or take a block, and a burst past an input's `max` waits for the next block (`[decide.event-overflow]`): a `max` of a few records serves a keyboard at any common block. A knob a person turns while the part plays is a Control or a param; a literal written back by a Grip rebuilds the Program, and a rebuild runs `init` again, which stops every voice.
- [audio.replay] **A replay is the log run again on the grid, with no device**: the same inputs at the same stamps give the same blocks and the same state hashes, natively and in wasm. What the device did (when it pulled, an underrun, the ring's depth) is in no log and changes nothing in the run.
- [audio.underrun] **An underrun is silence the person hears, and the run loses nothing.** When the ring is empty at a render quantum, the worklet plays silence for it and counts it; the run neither skips a block nor moves T, so after the gap the sound goes on where it left off, a little later. The status line shows the count, never silently. A run too slow for real time underruns steadily and plays every block late; the kit does not shed work for it (shedding voices under load is the package's choice, from what its state knows).
- [audio.transport] **Pause, scrub and Step are the timeline's**: paused, the run makes no block, the ring drains and the worklet plays silence without counting underruns; scrubbed back, nothing plays (the run shows a past moment); Resume from a scrubbed moment plays on from there, a branch, as on any clock. Step makes one block and plays it.
- [audio.views] **A view shows the run's T, which is ahead of the sound by what the ring holds**: a meter drawn from the state moves up to one ring depth before its sound is heard. The status line's T is the run's.

## Not in the language

**[later.list]** Not in the language yet: exclusive range bounds (`above: <x>`); ranges on number types other than `f64` and `int` (`f32` is built for the GPU, `[gpu.whole]`); a name used exactly once (`ref(<ns>, { use: "once" })`); a test of a name's type; an event output of a union; views and UI declarations (the `ui` block, specified in [VIEWS.md](VIEWS.md)); a value or event output per declared name; a Program holding another Program (parked). Workbench files are [WORKBENCH.md](WORKBENCH.md)'s.

## Settled

Each rule below makes explicit what an implementer would otherwise guess.

### Words and declarations

- **[settle.mod-words]** `name`, `builder`, `language` and `file` start a declaration only at the top level, after an optional `pub` or `export`; `export` is a word only there; anywhere else they are identifiers (so `<p>.name`, a local `file`). `new` is a word only at the start of a type in a builder field, a case's field or a parameter. `shared` and `from` are words only in a `name` declaration, `out` only before a state field, `gpu` only before a function type, `last` and `min` only inside a list type's brackets (`min` stays the core's function elsewhere), and `in` with `...` only in a ranged type and in `param`'s `in:` label. `...` is never an expression of its own.
- **[settle.builder-names]** A builder's step names are its field names, the case names of its union-list fields, and the step functions (`[step.function]`) whose first parameter takes it. They must all differ: a clash is refused at the declaration. A builder may not declare a field called `name` (`[value.name]`).
- **[settle.builder-start]** A chain starts with `<B>()`, with no arguments. A builder value is made only by a chain; `<B>(<field>: <v>)` is refused. `<p>.with(…)` works on it, as on a record, in a step function.
- **[settle.builder-equality]** `==` on a builder value, or on any value holding a function, is refused, and so is `==` on the view package's `Node`, the one union that may hold a function (its `surface` case: VIEWS.md `[gpu.surface-value]`). A `Node` is also refused in a port and in a state field (A072, A083).
- **[settle.required-missing]** A required step that is never called, a step called more than its form allows, and a list or map field with fewer than its `min` items or more than its `max` are refused at the Program's `let` (or the nested chain's argument), naming the field and the count.
- **[settle.optional-list]** A list or map field is never optional: `[<T>]?` and `[<Name>: <T>]?` as a field's type are refused, since no call already gives an empty one. `min` and the `[<T> min <n>]` form belong to builder fields only; elsewhere a list type takes only `max` (`[decide.capacity]`).
- **[settle.empty-case]** A case with no fields is called with empty parentheses: `.<case>()`.

### Ranges

- **[settle.range-bounds]** A bound is a number literal, a negated literal or a constant of the base type; it is finite, and `<lo>` is at most `<hi>`. An `int in` range takes integer bounds; an `f64 in` range takes either, as a literal place (`[num.literal-place]`).
- **[settle.range-anywhere]** A ranged type may stand anywhere a type goes: an item (`[f64 in <lo>...<hi> max <n>]`), a tuple's part (`(<Name>, <Name>, f64 in <lo>...<hi>)`), a map value, an optional (`f64 in <lo>...<hi>?`, the `?` covering the whole type), an alias.
- **[settle.range-arithmetic]** An operation on ranged numbers gives the base type: `<a> + <b>` of two `f64 in 0...1` is a plain `f64`. A range that lies inside the place's range fits as it is, with no conversion.
- **[settle.range-containers]** A list, map, optional or tuple of a ranged type fits where the same of its base type is expected (values are copies, `[values.copy]`), but not through `inout`, where types match exactly. A type parameter takes the base type (`[settle.inference-basic]`).
- **[settle.clamped]** `<x>.clamped()` is refused where the place has no range. `clamped` of `nan` gives `<lo>`, so a ranged `f64` never holds `nan`.

### Names

- **[settle.name-where]** Bare names resolve inside one Program's `let` expression: its chain and the lambdas written in it. A top-level `let` that is not a Program, and a function, cannot write a Program's name. A chain held in a `let` that is not a Program may declare no names.
- **[settle.name-compare]** Names compare with `==` and `!=` only; `<` on names is refused. A name is never a `String`: `String(<n>)` converts.
- **[settle.name-union-shape]** `[arg.name-union]` applies to a union whose every case has exactly one field and whose cases' kinds all differ (two typed variants of one kind are one kind). A name union is written only with the bare name: the case form, `.<a>(<n>)` or `.<a>(<field>: <n>)`, is refused, with an edit to the bare name (`[decide.fix-its]`). A spelling that is a name of two of its kinds is refused as ambiguous, with the tip to rename one.
- **[settle.new-params]** A function with a `new` parameter is a step: its first parameter is a builder, it returns that builder, and it is called only in a Program's chain, with a bare identifier for the `new` argument.
- **[settle.typed-binder]** In `<Name><X>`, `<X>` is the per-entry binder of `[typed.per-entry]` unless it names a type in scope (then it is that type, which must be in the kind's list) or a type parameter of the function around it.
- **[settle.typed-list]** A kind lists at least one type, each at most once, and each a number type, `String`, `Char`, `bool` or an enum: the types a `<Name>.Value` can print, order and key a map with. `i64` and `u64` are refused as a base (A062): a `<Name>.Value`'s cases hold `int`, `f64`, `String`, `bool` and `Char` only, so list `int` or `f64` in their place. Values of one type order as `<` does on them (enums by declaration order); `<Name>.Value` takes no interpolation format.
- **[settle.value-sources]** A `<Name>.Value` comes only from a read by an untyped name; there is no literal of one and no way to take its type back out. A module that needs the type reads by a typed name.
- **[settle.typed-values]** `.keys` of a `[<Name><T>: <V>]` gives `[<Name>]`; `.values` gives a list of `<V>` with `<T>` read as `<Name>.Value` (so a list of `(<P>) -> <Name>.Value` for a map of lambdas).
- **[settle.typed-literal]** A literal result of a lambda in a `[<Name><T>: (<P>) -> <T>]` field takes the core's defaults (`[num.literal-default]`); when that type is not in the kind's list, it is refused with the tip to write the type (`0.0`, `f64(<x>)`). A literal stands for a per-entry `<T>` only there, as the result of a lambda written in such a field (a builder's, or a case's: `.<case>([<new name>: (<b>) => 2.5])`); anywhere else (a map's value, an argument) it is refused as no per-entry value. The same holds for `true`, `'a'` and a string literal, which default to `bool`, `Char` and `String`. A result that is no bare literal is typed as it is, and that type is the name's; the kind must list it (`[typed.declaring-field]`).
- **[settle.name-from-text]** `<Name>(<text>)` for a kind the Program declares looks in the Program being run (or, in `check`, the one being checked). An event input record refused because of a name never reaches `step` and does not count toward the port's max; the host reports it. It runs anywhere, `init` included (`Op("a")` in `init` looks in the Program being run).
- **[settle.data-strings]** Every string a `name … from` path reaches must be an identifier (`[settle.lex-misc]`) and not a reserved word, and each must appear once: otherwise a load error naming the file and the path.
- **[settle.data-entry]** `<path>` goes through records and lists only, not maps. `<n>.entry` is the record that holds the path's last field; when the path ends in `[]` (a list of strings), it is the string itself.
- **[settle.data-checked]** A package's files are read when it is checked, so data names (`<Name>.<id>` in module code, a bare name in a Program) are refused at check time, not only at build time. The host serves the files (and lists a glob's matches; a glob that matches nothing is an empty list). A host that serves no data files at all leaves the names of a kind read from them unchecked. In a data file, a `[String: <T>]` map is a JSON object.

### Programs, values and time

- **[settle.program-def]** A Program is a top-level `pub let` whose type is a `language`'s root builder. A `let` of another builder type is an ordinary build-time value.
- **[settle.value-name]** In a nested builder value, `name` is the Program's name, as at the root.
- **[settle.capture-more]** A Program lambda may also read the parameters and locals of a lambda around it, and constants the file imports (they are top-level constants of their own file).
- **[settle.build-errors]** A trap while computing a top-level `let`, a `file` that does not load, and an error `check` reports all stop the build, at the place they name. The host's budgets (`[decide.budgets]`) count at build time too.
- **[settle.param-call]** `param(…)` may be called only as a top-level `let`'s whole value in a file that holds a Program, or as the argument of a `Param` field; elsewhere, a field default included, it is refused. `in:` is required. The param's type comes from its value and bounds together, by `[decide.inference]` (`param(50, in: 0...500)` is `Param<int>`; a float literal among them makes it `Param<f64>`). The value must be in range. `<param>.value` is the base type, `f64` or `int`, and at build time it is the starting value. As the argument of a `Param<f64>` field, the field is the place (`[num.literal-place]`): `param(1, in: 0...2)` there is a `Param<f64>`. **A top-level `let` has no place**: its type comes from its literals alone, never from a field that later reads it, so `let <slider> = param(<value>, in: <lo>...<hi>)` with integer literals is a `Param<int>`, and a `Param<f64>` field that reads it is refused (A007, which names the `let` and offers float literals). Write `param(<value>.0, in: <lo>.0...<hi>.0)` for a slider a `Param<f64>` field reads. **The bounds take the param's own type**, named constants included: a bound of the other type is refused (A007, "A param's bounds must match the param's type"). A constant is no literal, so it never makes a top-level `let` an `int` param; give that `let` its place, `let <p>: Param<int> = param(3, in: <FLOOR>...<TOP>)`, with `int` constants. A use site never settles a type (`[settle.inference-basic]`).
- **[settle.param-names]** A top-level param belongs to its file, and every Program in the file may read it. A param in a field is named by its site path in the Program (`[settle.site-paths]`); how the host shows it is the host's.

### Checks, files and hooks

- **[settle.site-paths]** A site path starts at any builder value (each one knows where it was written; a helper `check` calls may take one) and continues with `.<field>` for a builder field or a record item's field, `[<i>]` with an `int` expression on a list field, and `[<n>]` with a name on a map field, repeated through nested builders: `site(<p>.<f>[<n>].<g>[<i>].<field>)`. It stops at a union item, a tuple, a lambda and a param: `site(<p>.<f>[<i>])` is the whole call, and a path may end at one of them but not pass through it. An index the Program does not have makes the site the field's. A path may pass through an optional read: `site(<p>.<f>[<n>].<g>[<i>])` where two fields declare `<n>`'s kind, so `<p>.<f>[<n>]` is a `<T>?` (`[decide.plain-read]`), is checked and refused nowhere, because a site names where a value was written and reads nothing; the same read as a value is still tested first. A path that ends at a record item's field, `site(<p>.<f>[<n>].<field>)`, is that field's own argument where the call wrote it, and the item's call where the field took its default.
- **[settle.problem-type]** `check`'s list holds a union (or an enum) the package declares, and `describe` takes that type. `describe` needs `check`, as `step` needs `init`. A problem type may not hold a function.
- **[settle.reads-results]** `reads` lists each name once, at its first read, and includes names written inside nested lambdas and data names written `<Name>.<id>`. A function passed by name, not a lambda, reads what its body writes, which for a module function is no Program name.
- **[settle.file-types]** A file's type is built from records, lists, `[String: <T>]` maps, optionals, `String`, `bool`, numbers (ranged ones included) and enums (a member's name as a JSON string). Unions, tuples, vectors, sets, `Bytes` (as a part: a `Bytes` file is `[file.bytes]`), functions and name kinds are refused at the declaration. JSON `null` is `none` for an optional and a load error elsewhere; a number into an integer type must be whole and fit, and into a range be in it; a key the record does not have is refused (the checker and the reader both refuse it, as a typo in data should be).
- **[settle.file-paths]** A file path is relative to the declaring file's folder, as `use` is (`[decide.file-imports]`), and may not leave the package. A path ending `.json` is JSON; any other is text, and its type must be `String` (`Bytes` reads any path as bytes, `[file.bytes]`). A glob is `<dir>/*.<ext>`, one `*` in the last part only; its map is in code-point order of the stem; a glob matching no file is an empty map. A path may not leave the package through a symbolic link either. Text must be UTF-8. `pub file` exports a file as `pub let` does a constant.
- **[settle.hook-shapes]** A hook's parameter types, their order and its return type are fixed; parameter names are free, except that ports are named by theirs. Hooks cannot fail and are not in scope as functions: code they share goes in a module function. A trap in a build-time hook stops the build; in a run-time one, the run.
- **[settle.language-one]** A package has at most one `language`, written `pub`; its builder is declared in the same package and is `pub`.
- **[settle.state-record]** `init`'s return type is a record. `text` needs `init` (it takes the state).
- **[settle.kit-types]** The kit's types, exactly: `enum Level { error, warning }`; `union Clock { tick(seconds: f64), frame, demand, audio(rate: int, block: int) }`; `record Time { now: f64, dt: f64 }`; `Site` is opaque (compares with `==`, made only by `site`, not printed); `Rng` is opaque and `<rng>.next()` is a changing function on it (it joins `[settle.collections]`' list for `[inout.call-on-value]`); `Part`, `In`, `Out`, `Frame`, `Field<T>` (`Field` alone is any field) and `Value` are the workbench's handles: opaque, never constructed, compared or printed, made only by the checker from a Program value in a workbench file (WORKBENCH.md `[wb.handles]`); a `Value` is any constant, erased, that a place of that type takes.

### Ports

- **[settle.port-shape]** Shape matching compares field names and types, in any field order, through nested records, enums (by member names) and ranges (exactly). A name kind matches only itself (`[pkg.kinds-nominal]`). A port's type may not hold a function.
- **[settle.port-items]** An event port's item is a record, or a union whose cases are its inputs (a case with no fields is an event with no data). A value input's type is any type with no function in it. So a list is an event port only when its item is a record or a union; a list of other items, with or without `max`, is a value input of that list type (`[f64 max 8]`, `[String]`).
- **[settle.port-names]** Port names, inputs and outputs together, are unique in a language. `t: Time` and `rng: inout Rng` are found by type, after `p`, at most one of each, under any name.
- **[settle.port-default]** A value input's default follows `[decide.defaults]`. A value input with no default must be connected by the workbench. Pushing past an event output's `max` traps `capacity`.
- **[settle.out-path]** An `out <port> = <path>` path goes through the state's record fields only: no index, no optional. It may not pass through another `out =` field; the field it ends at may be optional, and the port then is too. A derived field is read only: a write, an `inout` and `with` on it are refused (A072).

## Decided

Rulings on gaps.

- **[decide.kit-prelude]** The kit's names (`[mod.kit-names]`) join the core prelude in every file: a declaration or import of yours shadows them, and `core.<name>` reaches them (`core.Report`).
- **[decide.did-you-mean]** Every refused name, Program-declared or from a data file, gives the nearest name of its kind, and every name of the kind when there are 20 or fewer.
- **[decide.name-vs-local]** In a place typed `<Name>`, a bare identifier is a local or parameter of that spelling when one is in scope and its type fits the place (a loop's `<c>: <Name>`); otherwise it is the declared name. A local of any other type never hides a name (`[name.place]`'s case). So `for <c> in <cols> { <m>[<c>] }` reads the loop's `<c>`, not a column named `<c>`.
- **[decide.range-conversion]** A conversion into a range is written with an alias: `type <Alias> = f64 in <lo>...<hi>`, then `<Alias>(<x>)`, which traps `conversion` out of range (`nan` included). A ranged type has no one-word name, so `<T>(<x>)` has no inline spelling.
- **[decide.range-literals]** A value fits a ranged place without `.clamped()` when it is a literal or a negated literal in range, or its static type is a range inside the place's. A plain `let <k> = 0.5` used for a ranged field is an `f64` and needs `.clamped()` or a ranged type on the `let` (`let <k>: f64 in 0...1 = 0.5`).
- **[decide.range-function-types]** Function types match exactly, ranges included. A lambda written in place takes its types from the parameter, so this binds only a named function passed for a ranged slot.
- **[decide.plain-read]** `<p>.<f>[<n>]` is a plain `<T>` (`[name.read]`) when `<f>` is the only field, case field or `new` parameter that declares the kind, the kind is not `shared`, and `<f>`'s builder is a `language`'s root builder used in no other builder's field (so a Program holds exactly one such map). Otherwise the read is `<T>?`. A kind declared in a nested builder's map (one map per table) can be read in a sibling's map that lacks it.
- **[decide.value-write]** `<m>[<c>] = <v>` with `<c>: <Name>` and `<v>: <Name>.Value` checks; when `<v>`'s type is not the one `<c>` carries, the write traps `name-type`, a trap named in `[decide.trap-names]`. Writing a value read by the same name (`<m2>[<c>] = <m>[<c>]`) never traps, and the checker may prove more.
- **[decide.case-type-var]** A case's `<T>` (`[case.type-var]`) must appear in a typed name `<Name><T>` among its fields, and ranges over that kind's list; or in a key path `(<B>) -> Path<<T>>` among its fields, with `<B>`, which only the kit's `view` package declares (its Control kinds). Any union may hold a typed-name case; a value of one that holds a function follows `[decide.function-holders]`. Which `<T>` a Control kind plays stays the kit rule `[control.kinds]`; constrained type parameters are excluded (`[none.list]`).
- **[decide.function-holders]** A value read out of a builder that holds a function (a case, a list from `.values`) is treated as a function is (`[fn.lambda]`): it may be passed and kept in a `let`, a loop name or a pattern binder, and may not be stored in a `var`, the state, a port or a top-level `let` that is not a builder, nor returned, except a builder returned by a step function. So a `check` helper may take a `<Step>` and match it.
- **[decide.partial-builder]** A step function (`[settle.new-params]`, or any function called in a chain whose first parameter takes the builder and that returns it) sees the chain so far: it may not read a required field, which may not have been called yet; optional, defaulted, list and map fields read their value so far. The checker refuses a direct read (A074); a read it cannot see, through a helper, traps `unset`.
- **[decide.build-only-code]** `reads` and `site` may be called in code reachable from `check`, `describe` or a top-level `let`, and are refused in code reachable from `clock`, `init`, `step`, `text`, a builder's function or a value output. A lambda written in a Program's `let` runs while the Program plays, so it is a builder's function: `reads` and `site` are refused in its body and in what it reaches; the `let`'s own value expression stays build-time.
- **[decide.one-field-label]** On a one-field record or case (`[arg.one-field]`), the label is refused, with an edit that removes it, so there is one way to write the call, also when the field is a list or map that declares names (`.<many>([<new name>: <v>, …])`). A one-field item after a declared name takes no label either: `.<f>(<new name>, <v>)`.
- **[decide.default-clock]** A language with `step` and no `clock` steps on `.demand`. A `.tick` of zero, a negative or a non-finite number stops the run before it starts, reported by the host.
- **[decide.rng]** `Rng` is mulberry32, as `crates/wb-base/src/rng.rs`: `<rng>.next()` is the next `u32` divided by 2^32, an `f64` in 0 ..< 1. The host seeds it per run. So a seeded run gives the same stream on every backend.
- **[decide.time]** `t.now` is the seconds since the run started, at this step; `t.dt` the seconds since the previous step (0 at the first). On a `.demand` clock they are the host's time when the step runs.
- **[decide.event-overflow]** Past an event input's `max` in one step, the rest wait for the next step, in order: none is lost, for a plain list and a union list alike, and `last <n>` is the only form that drops. **Per-case limits (`[port.case-max]`):** records are delivered in the order sent until the next one would pass the total `max` or its own case's `max`; that record and every one after it wait for the next step, in order. Order across cases is kept and nothing is lost, so one case's burst can hold back later records of other cases.
- **[decide.gpu]** A function that goes into a `gpu (<P>) -> <R>` place is held to the GPU's subset: no recursion, no `while`, `for` only over a range or a list with `max`, lists only with `max`, no maps, sets, strings or failure, and no `f64`: its numbers are `f32`, `int`, `u32` and `bool`, and its vectors `vec2f` to `vec4f` (`[decide.vectors-f32]`). The check names the construct that leaves the subset, with an R code. The whole of it (where the word stands, the subset, traps refused unless proven, float to integer, captures as uniforms, the one narrowed `f64`, the codes and the `shading` package) is "GPU functions", above. Its tests are `crates/bench-ir/tests/it/decide_gpu.rs` (a passing subset and a refusal each for R001, R002, R004 and R007) and, finer, `gpu_slots.rs`.
- **[decide.package-exports]** A package is the `.bench` files its manifest (`wb-package.json`, `name` as `^[a-z][a-z0-9]*$`) lists; `use <package>` finds it by that name, which the host resolves as it resolves files today. Its exports are the `export` declarations of every one of its `.bench` files (`[pkg.export]`; `pub` ones are shared only among those files); two that give one name are refused when the package is checked.

The built-in `host` package, with its ports of requests and outcomes (`[host.outcome-port]` lifts A072 for an outcome input), is specified in [HOST.md](HOST.md).
