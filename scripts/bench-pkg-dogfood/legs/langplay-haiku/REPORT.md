# langplay-haiku: report (final message, saved by the main thread)

1. Runs: 1. 0 findings, "all passed", exit 0.

2. Misleading diagnostics: none. broken-language gave A066 with a nearest-name tip listing all six ids; broken-example gave a `noExample` problem at 6:3.

3. Fixes wished for: none.

4. Guesses: `file grammars: [String: String] = "data/*.peg"` as a glob map keyed by stem ([file.glob]; accepted); `out <port> = <path>` inside the record braces (accepted). Unmarked: the port `play: [PlayEvent max 40]` is one merged list of union cases, not one list per case ([port.union] "one event input per case ... delivered as one list" reads either way); `String(<name>)` gives the identifier text ([name.text]); `clock` written as `.demand`.

5. Strains: the per-input maxes (8, 8, 8, 8, 8, 4) cannot be written; a union list has one max, so one merged max of 40 and no per-kind cap ([later.list]).

6. Reached for first: `if let` (wrote `!= none` narrowing); JS `filter(...).length` and `.forEach` (used `.count` and `for`). No checker message needed.

7. The builder: easy. `language: LangId = .calc`, `example: int = 0`, `depth: int in 1...24 = 24`, `folding: bool = true`; the Program reads as `Playground().language(lisp).example(1).depth(12).folding(false)`.

8. Build time and run time: clear. File constants and LangId names are build time; init, step, text run time; `inout` state helpers.

9. Ports and state: six inputs collapse to one union list, order kept; `out x = analysis.x` worked well.

10. Packages, files and data: `file languages: LangFile` decoded with `grammar: String?`; `name LangId from languages.languages[].id` gave six ids; only pick and text needed `String(...)`/`LangId(...)` conversions.

11. Would change: a per-case max on a merged union input; say plainly in [port.union] whether the step parameter is one list of the union or one list per case.

12. Difficulty 3: the module was straightforward; the event port's per-input caps have no form and [port.union] reads two ways. Counts: langplay.bench 221 (2 GUESS, 1 STRAIN), playground.bench 8, broken-language.bench 5, broken-example.bench 6.
