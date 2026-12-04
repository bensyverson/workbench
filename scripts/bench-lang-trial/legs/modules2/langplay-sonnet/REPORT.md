# Report: langplay module, Sonnet (modules round 2)

Saved by the main thread from the leg's final message (condensed). check-modules.sh: no flags; GUESS 9, STRAIN 4.

1. **Difficulty: 3.** The builder was easy; six ordered inputs with per-input limits, name types and file-derived names took judgment calls.
2. **Guesses:** `name Language from languagesFile.languages[].id`; a file-derived name written `.calc` as a builder default; `Analysis()` as a field default; views read file constants, so the languages list and example titles are not copied into the state; depth arrives as `f64` and "round" is `roundHalfUp`; `int(held).clamped()` for ints; one union port with `max 40`; a bare `lisp` in the Program needs no import; the Program's `let lisp` and the name `lisp` don't clash.
3. **Strains:** one total max on the union port (wanted 8, 8, 4, 8, 8, 4); the glob file is keyed by a String stem, read with `String(lang)` (wanted keyed by `Language`); `pick` carries a `Language`, so "unknown language changes nothing" cannot be written, but a real page record would carry text; `Query.language` must be a String for `analyze`.
4. **Misled:** "one event input per case … each named by its case" read first as several parameters; the Names section says names come from a builder field, the data-file section reverses it; whether a bare `return` is allowed in a function with no return type.
5. **Reached for first:** a `Set<String>` of ids with a manual check (replaced by the name type); `switch` with default; `return;`; `Math.round`/`Math.min`.
6. **The builder:** easy; `.language(lisp).example(1).depth(12).simplify(false)` reads well. `lisp` is both the let name and the language name. The id refusal comes free, but its message can't be customized ("name the ids it does have").
7. **Build time and run time:** unsure whether a file read in `text` at run time is fine, and whether `check` can call `.entry`. No lambdas in the Program.
8. **Ports and state:** `out` fields pleasant; `language` doubles as the output. An `out` field of a name type: how does it serialize? `{language}` printing the id is handy.
9. **Change:** per-case `max` on a union port (`max source 8, grammar 8`); how a name literal is written in module code (defaults, patterns); an unknown id arriving on a port typed as a name; customize `name … from`'s refusal; glob files keyed by a name type; bare `return`; what views can read; whether the `let` name and the Program's names share a scope.
