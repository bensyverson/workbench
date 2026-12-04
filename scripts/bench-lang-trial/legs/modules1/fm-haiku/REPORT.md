# Report: FM synth module, Haiku (modules round 1)

Saved by the main thread from the leg's final message. check-modules.sh: one flag (`.title("epiano")`, text, left); GUESS 13, STRAIN 2. The leg did not open pitch.bench or graph.bench (they don't exist); names and signatures assumed.

1. **Difficulty: 4.** The builder and the check were clear once written. Hard: the union and describe patterns, the optional function field, and what a name can become in a string.

2. **Guesses**
- bits defaulted to 16 (no usual value given).
- Negative range bounds (`-24...24`, `-100...100`) assumed to parse.
- Optional function field written `((f64) -> f64)?`: the table covers `<T>?` and `(<P>) -> <R>` separately.
- Calling an optional function field after `if x != none`, and the if-expression form of that narrowing.
- Multi-field union patterns: `.selfCable(op, at) => …`; the pages show only single-field patterns.
- A name interpolating in a string: `"{op}"`. Not stated.
- Site paths indexed by a loop name: `site(p.ops[name])`.
- Assigning through a list in an inout state: `st.voices[i].held = false`.
- A self-cable also makes `order()` return none, so the cycle check reports twice.
- `order` called with `p.ops.keys` and Cable records with endpoints `source`/`target`.
- `Param<f64>?` as an optional builder field; `.brightness(param(1, in: 0...2))`.
- The key note does not apply transpose; brightness only held in state, not applied (brief doesn't say where).

3. **Strains**
- Program name typed twice: `pub let epiano = …` and `.title("epiano")`.
- A problem holds an Op name, but a name has no stated way to become text.
- The state copies the whole patch because text and the views get no `p`: "the state is a second copy of the module".
- A lambda field must be optional, so every key-on tests for none; a default lambda would be cleaner.
- Key-off search: no find-with-index on lists, so a var flag and an indexed loop.
- Cable records refer to a builder name type.

4. **Where the pages misled**
- Wrote `[]` for an empty list first (JS habit); bench.md gives only `[<T>]()`.
- How an optional function type is written: read the table twice.
- "Reading by a name never fails" for a builder field: unclear whether a state map keyed by a name also never fails.
- `name <Name>` at top level and "the one builder field keyed by it" read as two places to declare one thing, until the mapping clicked.

5. **Reached for first:** `[]` (rejected, fixed); `p.ops.keys` (accepted); avoided `from` as a field name (unsure if reserved); no ternaries.

6. **The builder:** easy for plain, ranged-with-default and named/repeated fields; doubt only on optional function and Param fields. The Program reads as expected: "the name in the first argument is visibly a declaration".

7. **Build time and run time:** clear that lets and params are copied into a lambda and the curve is called through `p`. Unsure whether a param in a lambda is read at run time, and whether check may call `order()` with a map's keys.

8. **Ports and state:** straightforward. An `out` field's default (`= 0`) guessed.

9. **What to change**, most important first
- How a name becomes text.
- A multi-field union pattern.
- How an optional function type is written, and calling it after a test.
- Show `[<T>]()` beside the list table, or allow `[]`.
- Let text/views read a constant without copying the patch, or state that they read only the state.
- Whether a name-keyed map read in state is optional.
- Whether a self-cycle is one problem or two.
