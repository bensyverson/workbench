# langplay-sonnet: report (final message, saved by the main thread)

1. Runs: 2. Run 1: 0 findings (before the GUESS and STRAIN comments were added). Run 2: 0 findings, after comment edits only. The first draft passed with no checker error.

2. Misleading diagnostics: none. Seen: `A066 not a Lang ... Did you mean lisp? The names are: ...` for the bad language; the build problem `noExample lisp has 6 examples ...` for the bad example. Unverified: whether `out <port> = <path>` fields must be left out of `State(...)`; left out, and it passed.

3. Fixes wished for: none.

4. Guesses (3): `depth(levels: f64)` on the port is a plain `f64`, since a ranged type would be refused on arrival rather than held to 1..24 (MODULES.md could say how a port rounds and holds a value); a pick always clears the selection, even for the same example; a `nan` depth changes nothing, since `int(nan)` traps. None settled by the build. Unmarked choices the pages settled: "the evaluator's message when there is none" read as evalState "none" or ""; `.demand` as the clock.

5. Strains (3): per-input maxes (8, 8, 4, 8, 8, 4) vs one total max on a union port ([port.union-max]; per-case max is [later.list]), used 8 for all; the grammar glob `[String: String]` is keyed by String, so `grammars[String(l)]`: a string stands for a data name, against rule 3 (wanted the glob keyed by `Lang`, or reading a glob entry from a name); the state keeps `languages` and `samples` because the task lists them, though [lang.program-not-copied] says state holds only what running changes.

6. Reached for first: a compactMap-style call (wrote a loop with `!= none`); `Math.round`/`clamp` (wrote `min(max(roundHalfUp(x), 1.0), 24.0)`); derived outputs as copied fields (used `out x = analysis.x`); a method `count(l)` (wrote a free function). The checker said nothing about these.

7. The builder: easy, all four fields optional with a default; `language: Lang = .calc` and `type Levels = int in 1...24` worked first time; a bare `lisp` as both the Program's let name and the language name is fine by [name.place].

8. Build time and run time: `check` reading `p.language.entry.samples.count` natural; `site(p.example)` accepted for a defaulted field; unsure whether `Lang(e.id)` in `init` (run time) is allowed ([settle.name-from-text] says "the Program being run"); the checker accepted it.

9. Ports and state: one union input `[Input max 8]` fit "in the order sent" directly; one-field cases need no labels; `.pick(language, example)` needed labels; `out parsed = analysis.parsed` very pleasant.

10. Packages, files and data: `file catalog: Catalog = "data/languages.json"` and `name Lang from catalog.languages[].id` easy, `.entry` made the check trivial; the typo refusal listed all ids; the string-keyed glob the one awkward part; needed no pub/export beyond `pub builder` and `pub language` (assumed the folder is not a manifest package).

11. Would change: read a glob file by a data name, or `name X from <glob>`; per-case max on a union port; say how a port value is rounded and held (a ranged port that holds rather than refuses); say whether `<Name>(<text>)` is allowed in `init`; say whether a state construction omits `out =` path fields.

12. Difficulty 2: the pages sufficed for a full pass with no checker errors. Counts: langplay.bench 209, playground.bench 9, broken-language.bench 6, broken-example.bench 7; GUESS 3, STRAIN 3.
