# Report: FM synth module, Sonnet (modules round 1)

Saved by the main thread from the leg's final message. check-modules.sh: one flag (`.title("epiano")`, text, left); GUESS 13, STRAIN 2.

1. **Difficulty: 2.** The builder, names and ports map onto the task closely. The friction is in a few unspecified corners: optional functions and params, ranged types in function types, and how hooks reach the Program's name.

2. **Guesses** (what would settle each):
- `order` is declared against a Cable it can't know. Assumed it was adjusted to take this file's `[Cable]`, called by position. A line on how a `use`d library meets a module's own record would settle it.
- Bits has no usual value in the task, so it is required in Settings and epiano passes 16.
- `transpose` is an `f64` so it adds to a note number without a conversion (task ambiguity).
- An optional function field is written `((f64 in 0...1) -> f64 in 0...1)?`, and a ranged type may appear inside a function type. The builder table has no optional-lambda row and says nothing on ranges in function types.
- An optional param field is written `Param<f64>?`. The table lists `Param<<T>>` with no optional form.
- Hook bodies go inside the `pub language` block. The page shows only signatures there.
- A union pattern binds all fields, `at` included, by position: `.selfCable(op, at) =>`.
- An `OpName` can go in string braces and prints as its identifier. The pages never say how to turn a name into text.
- A list call that returns an item (`removeFirst()`) may be used as a statement, dropping the result.
- An optional lambda field is tested with `p.curve != none`, then called as `p.curve(<v>)`.
- `.clamped()` takes its bounds from context (the curve's ranged return type).
- `var loudness: f64 in 0...1` is a legal local type and takes a ranged function result.
- `order(p.operator.keys, others) == none` is a legal way to test an optional return.

3. **Strains:**
- **Program name:** wanted `text` to name the Program from its `let`, but no hook receives that name. The builder has a `title: String` field that epiano repeats as `.title("epiano")`. The name is duplicated and can drift. (Both STRAIN lines are this.)

4. **Where the pages misled:**
- "The case's name is the problem's code" and the `<case>(<field>: <T>, at: Site)` shape suggested `at` is required. Settled on optional; the page never says.
- "`<f>: <T>?` or `<f> = <default>`" for a field of function type was unclear: the function-type row says "once".
- `fn <step>(…, <n>: new <Name>, …)` looked like the only way to declare a name until the `[<Name>: <T>]` row; the prose before the table is unclear.

5. **Reached for first:** a title field (fluent-builder habit); a tuple `Cable` (switched to a record for labels); `p.curve?.(v) ?? v` (JS optional call; dropped); `Array.from`/`.fill` initial state; `removeFirst()` as a drop (Swift; accepted); `Math.pow` (used `**`).

6. **The builder:** deciding forms was easy and mechanical. The Program reads naturally. Singular field names (`operator`, `cable`, `note`) read well in the chain but oddly in hooks (`p.operator[n]`, `p.note.map(…)`); no convention given. Forward name use is good.

7. **Build time and run time:** param capture clear from "params are ids". Unsure whether `check`/`describe` may use lambdas over `p`'s lists (assumed yes). Builder param `brightness` and top-level `let` param `curvePower` read the same, but only `brightness` is reachable from `p`. Nothing at run time uses brightness (views do); the pages don't say whether a view reads `p`.

8. **Ports and state:** `key: [Key] max 32` matched directly; `out` fields easy and liked. Copying operators, envelopes, cables, carriers and phrase from `p` into State is boilerplate: "views may read `p` too" would remove it.

9. **What to change**, most important first:
1. A way for hooks to read the Program's name (`p.name`, or an argument to `text`).
2. Say whether the `language` block holds bodies; show a six-hook example.
3. Rows for an optional function field and an optional `Param`; say whether ranges may appear in function types.
4. How a name prints in a string and converts to `String`.
5. How a union pattern treats `at`.
6. How a library function such as `order` takes a module-defined record like `Cable`.
7. Whether views and `text` may read `p`, to avoid copying it into State.
8. A `.clamped()` example with bounds from context; whether a ranged `f64` passes where `f64` is expected.
