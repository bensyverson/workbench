# Bench modules: defining a language in Bench

A **workbench** is a small language of your own plus the tools around it. You define the language in a Bench **module**, and people write **Programs** in it: a Program is a chain of calls that describes one thing (one sound, one page, one level). The module also says what happens when a Program runs.

This page adds to the Bench language draft (`bench.md`); everything there still holds. Syntax shown as `<name>` is a placeholder: don't type the angle brackets, and choose your own names from your task.

## The parts of a module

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

A module may be split over several files with `use`, which imports records, unions and names as well as functions. A **package** is the module's files together; another module imports from it with `use "<package>" { … }`, or with `use "<package>"` alone to reach every export as `<package>.<name>` and bring nothing in bare. `bench.md`'s rules for names apply: the core is a prelude, so a module may export its own `min` or `count` and a Program that imports it gets that one (the core's is `core.min`); two packages, or a package and your own declaration, that give one name must be told apart with `<package>.<name>` or renamed with `as`, a type as well as a function. Everything below may come in any order.

**What the kit gives without a `use`:** the types `Report`, `Level`, `Site`, `Clock`, `Time`, `Rng` and `Param<<T>>`, and the functions `site(…)`, `param(…)` and `reads(…)`, each described below.

## Ranges

`f64 in <lo>...<hi>` and `int in <lo>...<hi>` are number types that hold only values from `<lo>` to `<hi>`, both included. Either bound may be negative (`f64 in -<n>...<n>`). Use them for record fields a person sets: the bounds become the checker's rule, a slider's ends and a drag's limits.

- **A ranged number is still a number:** it goes anywhere its base type (`f64` or `int`) goes, with no conversion.
- A ranged field may have a default: `<field>: f64 in <lo>...<hi> = <default>`, and so may an `int in` field.
- **A range may stand in a function type:** `(f64 in <lo>...<hi>) -> f64 in <lo>...<hi>`. A lambda's result is a return like any other: into a ranged return type it needs `.clamped()` or a conversion.
- A number literal written for a ranged field is checked where it is written.
- **The other way, a plain number into a ranged place** (a field, a return, an argument, a `var` typed with a range), needs one of: `<x>.clamped()`, held to the range of the place it goes to; or `<T>(<x>)`, which stops the run if out of range, as `int(<x>)` does.

## Names a Program declares

`name <Name>` declares a kind of name. A Program declares each name of that kind by writing it as a bare identifier, with no quotes, in the one builder field keyed by it (below): the `name` line says the kind exists, and that field is where a Program's names of it come from. After that, a field or argument of type `<Name>` takes only a declared name: a typo is refused with the nearest declared name.

- Names may be used before the call that declares them; the whole chain is one scope, **nested builders' chains included**: a name declared inside a nested builder is found in that builder's value, and is usable everywhere in the Program.
- **Names of different kinds may share a spelling** (a source and a column both named `<n>`): the type of the place decides which is meant.
- Each name is declared once in a Program.
- A name is a value: it can be stored in a record, a list or the state, and compared with `==`.
- **Exporting:** `pub name <Name>` lets other files `use` it. Files of one module may `use` each other.
- **A name in a place typed `<Name>`** is always that kind's name, even if a `let` has the same spelling.
- **A name as text:** in a string's braces it prints as the identifier the Program wrote (`"{<n>}"`), and `String(<n>)` gives that text.
- **Reading by a name never fails:** for a field `<f>: [<Name>: <T>]`, `<p>.<f>[<n>]` with `<n>: <Name>` gives a `<T>`, not a `<T>?`. A map of your own keyed by `<Name>` (in the state, say) reads as any map does: `<T>?`.

## Names that carry a type

`name <Name><T in <T1>, <T2>, …>` declares a kind of name each of which carries one of the listed types, as a table's column carries the type of its cells: `name <Name><T in f64, String, bool>`. `<Name><f64>` is a name of this kind whose type is `f64`. `<Name>` alone is one of any of the listed types, so a `[<Name>]` may mix them.

- **The field that declares a name fixes its type.** `<f>: [<Name><f64>: <Item>]` declares names whose type is `f64`; where a Program chooses the type, give one field per type. In `<f>: [<Name><T>: (<P>) -> <T>]`, each name's type is its own lambda's result type, and in `(<P>) -> <T>?` the same without the `?` (a lambda that may give nothing).
- **In `[<Name><T>: <V>]`, the `<T>` belongs to each entry:** each entry's value type uses its own key's type. The type is complete as written, so it may stand anywhere a type goes (a field, a parameter, a return, a case's field, an alias) with no type parameter on the function around it: `type <Row> = [<Name><T>: <T>]`, `fn <f>(<r>: <Row>, <make>: [<Name><T>: (<P>) -> <T>?])`.
- **Reading such a map.** With `<c>: <Name><f64>`, `<m>[<c>]` is an `f64?`, and `<m>[<c>] = <x>` takes an `f64`. With `<c>: <Name>` (any of the listed types), `<m>[<c>]` is a `<Name>.Value?`, a value of whichever listed type `<c>` carries. It compares with `==`, `!=` and `<` to another `<Name>.Value` (values of two different types compare by the order the types are listed in), prints in a string's braces, tests `== none`, may be a map key or set member, alone or in a list, and copies into another such map: `<m2>[<c>] = <m>[<c>]`. `<` on `bool` puts `false` first.
- **A name and its value that come out together keep their shared type:** the key and value of one entry of `[<Name><T>: (<P>) -> <T>]`, or the fields of one case that share a `<T>` (Builders, below). So `for (<c>, <f>) in <p>.<field> { <m>[<c>] = <f>(<x>) }` is accepted.
- **A typed name is a name of its kind:** a `<Name><f64>` goes wherever a `<Name>` is expected (into a `[<Name>]`, say), and `[new <Name><f64>]` declares typed names in a list field.
- A typed name may be passed to a generic function (`bench.md`): `fn <get><T>(<m>: [<Name><T>: <T>], <c>: <Name><T>) -> <T>?`. Inside it, `<T>` is one of the kind's listed types, so a `<T>` from it may also use `<`.
- **One name declared in several places:** `name <Name><T in …> shared` lets a Program declare the same name more than once, each time with the same type, and the declarations are one name. Use it where one thing is listed in several places, as a column is in every table that has it. A second declaration with another type is refused.

## Names a data file declares

`name <Name> from <file constant>.<path>` declares a kind of name whose names are the strings at `<path>` in a file (Files, below): `<path>` goes down through records and into lists with `[]`, as `<catalog>.<items>[].<id>`. A Program writes one as a bare identifier, as it writes any name, and a typo is refused at build time with the nearest. `<n>.entry` gives the record in the file the name came from (the item of `<items>` holding it), never `none`. Use this wherever a Program picks something a data file lists, so no string stands for it.

- **`name <Name> from <glob constant>`** (a `file` glob, Files below) declares one name per matching file, its file name without the extension. `<n>.entry` is that file's value.
- **In the module's own code** such a name is written `<Name>.<id>`, or `.<id>` where the type is known, as an enum's member is: `<field>: <Name> = .<id>` gives a builder field a default.
- **From run-time text:** `<Name>(<text>)` gives a `<Name>?`. A field of type `<Name>` in an event input's record is checked when the record arrives, and one whose text is no such name is refused there, so `step` only ever sees names. This holds for a name the Program declares, too.
- A typo in a Program is refused with the nearest name, and with every name when there are 20 or fewer.

## Builders

A builder is a record whose fields are the steps of a chain. Each field's type says how its step is called:

| Field | How a Program calls it |
|---|---|
| `<f>: <T>` | required, exactly once |
| `<f>: <T>?` or `<f>: <T> = <default>` | at most once. This works for every `<T>` below too: `<f>: ((<P>) -> <R>)?`, `<f>: (<P>) -> <R> = (<x>) => <expr>` (a default lambda), `<f>: Param<f64>?` |
| `<f>: [<T>]` | any number of times; each call adds one item. Limits go inside the brackets, as everywhere in Bench: `[<T> min <n>]`, `[<T> max <n>]`, `[<T> min <n> max <m>]` |
| `<f>: [<Name>: <T>]` | any number of times; each call's first argument declares a new `<Name>`. Limits as above: `[<Name>: <T> max <n>]` |
| `<f>: [new <Name>]` | any number of times; each call declares one name and holds nothing else: `.<f>(<new name>)`. As a case's field, a list of names: `.<case>(<field>: [<new name>, <new name>])` |
| `<f>: [<Union>]` | each case is a step of its own, called by the case's name: `.<case>(<field>: <v>, …)`. Every call of every case goes into the one list, **in the order the Program made them**. Use it where the order across different steps matters. Limits as above |
| `<f>: (<P>) -> <R>` | once, with a lambda (`gpu (<P>) -> <R>` when it must run on a GPU) |
| `<f>: Param<<T>>` | once, with a param (below) |
| `<f>: <B2>`, `[<B2>]`, `[<Name>: <B2>]` | with a chain of another builder as the argument: `.<f>(<B2>().<step>(…).<step>(…))`, or `.<f>(<new name>, <B2>().<step>(…))` for a named one |

**Arguments.** When the item is a record, the call passes its fields by label, in any order, and the record's defaults fill the rest: `.<f>(<field>: <v>, <field>: <v>)`. A record or a union case with **one field** takes it with no label: `.<case>(<v>)`. A step that declares a name takes the name first: `.<f>(<new name>, <field>: <v>)`. When the item is a tuple, its parts go by position: `.<f>(<a>, <b>, <c>)`. When the item is a single value, it is the one argument: `.<f>(<v>)`. Labels are used only for a record's fields.

**A case that declares a name.** In a union used as a builder field, a case's field typed `new <Name>` declares a name, and the Program writes it first, with no label: `<case>(<n>: new <Name>, <field>: <T>)` is called `.<case>(<new name>, <field>: <v>)`. A case's field typed `[<Name>: <T>]` declares one name per key: `.<case>(<field>: [<new name>: <v>, <new name>: <v>])`. Such a case may write `<T>` for a type its own fields fix together: `<case>(<n>: new <Name><T>, <f>: (<P>) -> <T>)`.

**A name of one of several kinds.** A union whose cases each hold one name of a different kind, `union <U> { <a>(<n>: <Name1>), <b>(<n>: <Name2>) }`, is written with the bare name: a field `<f>: <U>` is called `.<f>(<n>)`, and the name's kind picks the case.

**A step with logic of its own** is an ordinary function, called through the chain by `bench.md`'s rule that `<a>.<f>(<b>)` means `<f>(<a>, <b>)`. A parameter marked `new` declares a name at the call: `fn <step>(<p>: <B>, <n>: new <Name>, …) -> <B> { … return <p>.with(…) }`.

**Name each field for its step, in the singular:** the Program calls `.<f>(…)` once per item, so a field of operators is `operator`, read in the hooks as `<p>.operator[<n>]`.

**The value.** A finished chain is a value of type `<B>`, and the hooks read its fields as plain values: a map field is a map in the order the Program declared it, a list field a list, an optional field `none` when not called (test it with `!= none`, then use it, a lambda field included: `if <p>.<f> != none { … <p>.<f>(<v>) … }`). Every builder value also has `<p>.name: String`, the name of the Program's `let`.

## Worked example: typed names, declared and read back

The module's side, in placeholders. `<Key>` is a kind of name whose names carry a type; `<Item>` is what each name is computed from; `<Step>` is a union list field, one case declaring one name, another declaring several.

```
name <Key><T in f64, String, bool> shared
type <Bag> = [<Key><T>: <T>]                        // each entry's value has its own key's type

union <Step> {
  <one>(<k>: new <Key><T>, <make>: (<Bag>) -> <T>),   // .<one>(<new name>, make: (<b>) => …)
  <many>(<made>: [<Key><T>: (<Bag>) -> <T>]),          // .<many>(made: [<new name>: (<b>) => …, …])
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
      .<keep>(<test>) => if !<test>(<out>) { return none }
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

The Program's name is the name of its `let`; the `let` needs no type (a Program's type is its chain's). One file may hold several. A Program file may also hold top-level `let`s and functions that the chain uses.

## Build time and run time

- **Build time** is when the workbench is loaded. Every top-level `let` is computed then, once: any expression is allowed, not only a literal. `check` runs then, and every `file` is read. There is no clock and no randomness.
- **Run time** is when the Program plays: `init` once, then `step`, `text` and every lambda, many times.
- **A builder value is the only record that may hold a function**, anywhere inside it: in a function-typed field, or in a case of a union item in a list field. It never changes once built. At run time the hooks get it as `<p>`, and call a lambda field as `<p>.<f>(<args>)`.
- **A lambda in a Program may use the file's top-level `let`s** (their values are copied in), **params and names, and nothing else.** It may call any function in scope (the module's `pub` functions it `use`s, the file's own, the core's); the limit is on what it captures, not on what it calls. This limit is a Program's alone: a lambda inside a module's own functions (a `filter` in `check`, a `map` in `step`) reads whatever is in scope there, as in any Bench function.
- **A lambda is pure.** It changes nothing: what it would change, it returns. A random number is passed to it as an argument.

## Params

A param is a number a person can change while the Program plays, with a slider. `param(<value>, in: <lo>...<hi>)` makes one, at build time, as a top-level `let` in a Program file or as the argument of a `Param<<T>>` field. **A top-level param is a slider by itself**, named by its `let`: no builder field needs to list it, and the Program's lambdas use it by that name. Its type is `Param<f64>` (or `Param<int>`). `<param>.value` is its value now: read it in a lambda or in `step`. A param is an id, so a lambda that captures it always reads the current value.

## Checks and problems

```
union <Problem> { <case>(<field>: <T>, at: Site), <case> }
```

- `fn check(p: <B>) -> [<Problem>]` finds everything wrong with a Program, at build time, beyond what the types already refuse. Return every problem it finds, not only the first.
- `fn describe(e: <Problem>) -> Report` says each problem in words. `Report` is a record the kit gives:
  `record Report { level: Level = .error, message: String, tip: String? = none, at: Site? = none }`, where `Level` is `.error` (the Program does not build) or `.warning` (it builds, and the warning is shown).
- `site(<path>)` is where in the Program a value was written, for `at`: `<path>` is a path from the check's builder parameter, such as `site(<p>.<f>[<i>])` or `site(<p>.<f>[<n>].<field>)`. A case needs an `at` field only if its problem has a place; one without is shown at the Program's `let`.
- The case's name is the problem's code.
- `reads(<f>, <Name>)` gives the names of kind `<Name>` that a lambda's body reads, in the order written, without running it. `<f>` is any function value a builder holds (a field, a map value, a case's field, or one taken out of them into a `let`), since each one is a lambda the Program wrote. Only build-time code may call it: `check`, and any function `check` calls. `check` uses it to refuse a lambda that reads a name it cannot have yet, such as a column before the step that makes it.
- In `describe`, a pattern names the fields it binds, in any order, and may leave some out: `.<case>(<field1>, <field2>) => …`.

## Files

- `file <constant>: String = "<path>"` is the text of one of the package's files.
- `file <constant>: <T> = "<path>.json"` is a JSON file decoded into the type `<T>` (records, lists, maps, strings, numbers, booleans; an optional field may be missing from the JSON).
- `file <constant>: [String: <T>] = "<dir>/*.<ext>"` is every matching file, keyed by its file name without the extension: `"<dir>/<stem>.<ext>"` is under the key `"<stem>"`.
- A JSON key that is missing reads as `none` for an optional field and as the default for a field with one; missing anywhere else is a load error naming the file and the path.

A file is a constant, read once at build time: any function may read it.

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

- **The block holds the hooks' bodies**, written as any function is, and they may call the module's other functions and read its constants and files. Only these six functions may go in the block, each with this shape; each is optional, but `step` needs `init`. One in full:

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
- `<State>` is a record you declare: what the run remembers between steps and changes. `init` makes the first one. A record from a library that you keep in the state can be made empty with `<Rec>()` when every one of its fields has a default, so a library meant for this gives them.
- **What the Program says needs no copy in the state:** `text` gets `p`, and so do the views, which draw the state and the Program together. Keep in the state only what running changes.
- `Clock` is `.tick(<seconds>)` (step at a fixed rate), `.frame` (step once per screen frame) or `.demand` (step only when an input arrives or a param changes).
- `text` describes the run in a few lines, for a model reading the screen.

## Ports: how a running Program talks to the page and to other packages

The parameters of `step` after `st` and `p` are its ports, named by the parameter's name:

| Parameter | It is |
|---|---|
| `<port>: [<Rec> max <n>]` | an **event input**: the records sent since the last step, in order, at most `<n>` per step, none lost |
| `<port>: [<Rec> last <n>]` | an event input that keeps only the latest `<n>` records |
| `<port>: [<Union> max <n>]` | **one event input per case** of the union, each named by its case, delivered as one list in the order they were sent |
| `<port>: <T>` or `<port>: <T> = <default>` | a **value input**, read now; with a default it need not be connected |
| `<port>: inout [<Rec> max <n>]` | an **event output**: it starts empty each step; push what you send |
| `t: Time` | not a port: `t.now` and `t.dt`, in seconds |
| `rng: inout Rng` | not a port: random numbers, `rng.next()` in 0 ..< 1 |

**Separate event inputs share no order.** Each parameter's list is in the order its own records were sent, but nothing says whether a record on `<port1>` came before one on `<port2>`. When the order across inputs matters (an edit and a reset sent together must not swap), declare one union with a case per input and take one list of it, `<port>: [<Union> max <n>]`: the kit then delivers every case in the one order they were sent. `<n>` is the most records per step of all its cases together; past it, the page keeps the first and the latest of each case.

A **value output** is a field of the state marked `out`, and like any field it may have a default: `record <State> { out <port>: <T>, <field>: <T> }`. Whatever the field holds after a step is the output, and `init` gives its first value. **An output that reads deeper** names a path in the state instead of holding a copy: `out <port> = <field>.<field>`, its type the path's.

A `///` doc comment on a parameter or a field is the port's description, shown to people.

**Records on a port are matched by shape.** Two packages connect when the records have the same fields with the same types, whatever each package calls its record.
