# Diagnostics and codes

Read this when you write your own checks, or meet a code you do not know.

## The letters

| Letter | What | When |
|---|---|---|
| `D…` | a bad definition (your Dialect or Grammar) | when the file loads |
| `B…` | a Program the builder refuses, or a builder-stage check | while the Program builds, and at `.check()`/`.build()` |
| `L…` | a lambda's error | only once the Program builds clean |
| `S…`, `P…` | the subset parser's syntax lines; an `S…` line may be a warning (`==` is S116), not a refusal | with the lambda checks |
| `C…` | the checker itself: C001 the file could not load the grammar or export a Program, C005 your definitions threw | any time |

**The order matters.** Any builder-stage error, including one from your own checks, stops lambda checking for that Program. So fix `B…` errors first, and do not judge a lambda rule by a Program that also fails a builder check.

Codes you will meet:

- **D**: D001 an unknown key, D002 an unknown type, D007 a name declared twice (also a member `environment` repeats), or a Dialect named `page`, the built-in page's name, D010 a method-name clash, D011 an import from anywhere but `"kit/define"`, or a `ref` outside every instance its `within` names, D015 state without `record: "calls"`, D021 a bad effect declaration, D022 an instance reachable another way.
- **D037** and **D038** are the `D…` found while a Program builds, in a check of yours ([API.md](../API.md) ▸ "A check that reads a held Program"). D037: it read `ctx.programs` by a name that is not there; it points at the check's line in your Grammar file and lists the names there are. D038: in a Grammar that holds Programs, it returned a Promise (`async`); it points at the Program's line the check was for.
- **S301**: build-time code read a handle (`<part>.out.<port>` and the like) as a value, or `scanHandleTests` found one tested or compared in a file's text. Pass the handle where a `handle()` goes ([API.md](../API.md) ▸ "Arguments").
- **B**: B001 no such method, B002 a duplicate name, B003 a ref to nothing, B004 a bad value, B005 a required slot or child missing, B006 a second `once` call, B008 a free name not allowed, B009 a rejected name, B011 a convention's refusal, B012 a helper made by another function, B013 a name a lambda cannot see, B015 a param read by anything but its name, B018 a name used a second time where `ref(ns, { use })` takes each once, B019 a name never used where `ref(ns, { use: "once" })` takes each exactly once, B016 the root opened twice, B017 a run that opens the root and returns something else.
- **B, in a file of several Programs:** B020 a Program opened and never handed, itself or through one that holds it, to the Program the file returns (of strays that hold each other, each one in the ring), B021 a held Program's param read through `$` at build time ([API.md](../API.md) ▸ A Program).
- **L**: L002 a rejected member, L003 a type error (including the strictness options), L004 an effect its slot's `may` lacks, L007 a loop the kit cannot bound, or recursion, L012 an expression body where a block is required, L013 a write to a read-only member, L014 a helper parameter given two types, L017 a total changed other than by `+=` or `++`, L018 a handle used as a value.

Every diagnostic carries a tip or a fix: read it before guessing.

## Your own checks

Report with `ctx.error(code, message, { tip, arg, suggest, fix, at })`, or with `ctx.warn`, which takes the same and stops nothing:

- **`code`**: one letter of your own and three digits. `B C D H J K L N P S U V W` are reserved, and `ctx.error` with one throws.
- **`arg`**: an argument's position, or a path into it, written as a list: the position, then each key and index on the way down (`arg: [<n>, "<key>", <i>, "<key>"]`). The diagnostic carries it; the error still lands on the call's line.
- **`fix`**: code to write instead. It prints as `fix: write <fix>`, so put advice in `tip`, not `fix`.
- **`tip`**: advice. The checker prints it on the same `fix:` line when there is no `fix`. With neither, the line reads `fix: no fix given: …`.
- **`suggest`**: a list of names. It appends ` Did you mean '<name>'?` (a leading space, no full stop of its own, so end your message with one) when the string at `arg` is close to one of them: within about a third of its length by edit distance, **comparing the whole string**. So `suggest` only helps when the argument is the name itself; for an address like `"<part>.<port>"`, split it and call `didYouMean(<piece>, <names>)` (exported from `"kit/define"`; it returns that same sentence with its leading space, or `""` when nothing is close) in your message, with no `suggest`.
- **`at`**: `{ slot: "<slot>", name: "<declared name>" }` places the error at the call of that slot whose `name()` argument is that name; `{ slot: "<slot>", index: <n> }` at the nth call of the slot (the first when neither is given). It reads the calls of the construct the check belongs to: the root's check places the root's own calls and a child construct's check its own, never each other's, and a slot's check the calls made so far. A name is compared as the record keys it, so every key of `record.<slot>` finds its call. A call that is not there throws, as an `at` with no `slot` does: that is a mistake in the check. Without `at`, a construct's or root's error lands on the line that opens it, and a slot's on its own call.
- **`at` inside a call**: add `arg: <n>` and `path: ["<key>", <i>, …]` to name a place in that call's argument; the message then opens with the place as B004 says it (`argument 1, key '<key>', item 2: …`). `ctx.nodes("<slot>")` (API.md, "A check over a nested value") gives each value of a named shape with such an `at` ready to pass. An `arg` that is not a position, a `path` that is not a list, or a `path` with no `arg` throws with your code.

A slot's `check(call, ctx)` runs at the call. A construct's `check(record, ctx)` runs at `.check()`/`.build()`; the root's sees `units`. A root check cannot point at a helper or constant (`at` names a slot's call, not a unit): without `at` its errors land on the line that opens the Program.
