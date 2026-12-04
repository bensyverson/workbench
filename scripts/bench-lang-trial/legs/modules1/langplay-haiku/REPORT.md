# Report: langplay module, Haiku (modules round 1)

Saved by the main thread from the leg's final message. check-modules.sh: one flag (`.language("lisp")`, left); GUESS 14, STRAIN 4.

1. **Difficulty: 4.** The pages cover each piece, but the parts that interact (state with an Analysis that exists only after a run, six ports with no shared order, where the language block's bodies go) took several passes.

2. **Guesses**
- `file grammars: [String: String] = "data/*.peg"` keys by file name without extension (wants an example of the key form).
- A sample with no `grammar` key in the JSON reads as none.
- Query's fields are exactly those the task names.
- An out field may carry a default (`out x: T = v`).
- Level, Site and Clock come from the kit.
- A language with no samples cannot occur.
- errorLine/errorColumn read only when the parse failed.
- A negative example number is also a check error.
- Union cases in a match arm bind fields by position.
- A ranged builder field assigned into a plain int state field.
- `roundHalfAway` for "round it"; a NaN level skipped.
- A field path narrowed by `== none` gives a plain Analysis when bound with `let a = st.analysis`.
- `lines.push(x)` (the list table names push only as `push(<x>, …)`).
- Empty evalState prints no result line; gaveUp "" means it did not give up.

3. **Strains**
- The language id is a String (data text); a kit-declared name for data ids, or a typed `LanguageId`, would fix it.
- PlayState holds `analysis: Analysis?`, because Analysis has no default the leg could write.
- In init, `found ?? catalog.languages[0]` is a fallback check already rules out: no way to say "unreachable here".
- Six separate ports cannot keep one order across all six; the file applies them in a fixed order, which can reorder a pick and an edit sent together. (The leg did not use the merged union input modules.md offers.)

4. **Where the pages misled**
- The language block's signatures without bodies read as declarations of functions defined elsewhere; then put full bodies in the block (not marked GUESS, should have been).
- "Problem" as a placeholder collides with the library's exported `Problem` record; named its own `PlayProblem`.
- `Report`'s `level: Level = .error` shows the member form only; the type's spelling never given.

5. **Reached for first:** `lines.push(...)`; `if let` (refused; used `== none`); string `match` arms (accepted); `arr.find(...)` (accepted); `Math.min` for clamping (dropped for `int(min(max(…)))`; no number clamp).

6. **The builder:** easy; `Playground().language("lisp").example(1).depth(12).folds(false)` read as expected.

7. **Build time and run time:** unclear whether file constants and top-level functions are reachable inside block bodies, and whether a lambda in a module file (not a Program) may read the enclosing function's parameters.

8. **Ports and state:** workable. Out fields copied from the analysis by hand: the most awkward part.

9. **What to change**, most important first
- Where a language block's bodies go; show one full function.
- A way to name data-file ids as a type, or say a String is the answer.
- A state holding a value before the first analyze, or a default for a library record.
- Whether event ports share an order across ports, and a way to keep one order.
- The spelling of Level and Site; what the kit provides by name.
- A multi-field union case in a match arm.
- Whether an out field may take a default.
