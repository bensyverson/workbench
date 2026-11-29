**Difficulty: 3**

The hardest part was saying which program a piece is about. A one-program page should never have to name its program, while a five-program page must name it nearly everywhere. Some pieces are also about several programs at once, and in different senses: one editor *switching* among five texts, one knob *driving* three voices, one problems list *merging* two programs. None of this could use a dotted path in a string. I settled on a single trailing `.of(…)` with a rule for when it is left out, but that rule had to differ by kind. For `editor`, `problems` and `log` it means all programs; for `view`, `knob` and `readout` it means the only program that has that name, and is otherwise an error. That asymmetry is where a small model is most likely to slip. I kept it because a uniform "left out means all" would turn a forgotten `.of` on a knob into silently linked knobs, and always requiring `.of` makes the commonest client noisier. The checker message for that case prints both corrected spellings. The second hardest was "if the run breaks, show one line and nothing more": a general conditional needs an expression language, which the notation forbids, so I stopped at one named case, `.whenBroken(piece)`.

The six examples pass a JavaScript syntax check as ES modules; nothing else was run, since there is no reader or checker to run them against. The program text files they name (such as `./curve.plot`) are not handed in.

Files are in the working folder:
- DESIGN.md
- REPORT.md
- examples/1.js
- examples/2.js
- examples/3.js
- examples/4.js
- examples/5.js
- examples/6.js
