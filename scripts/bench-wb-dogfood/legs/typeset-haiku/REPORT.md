# typeset-haiku: the leg's report (condensed by the main thread, session 54)

- **Runs:** 2 check.sh runs: 14 findings, then 13. Real: A034 `let sample` needed a type (`String`).
- **Misleading:** stand-in A007/A033; A034 should say why a string literal is not enough (and offer `let sample: String = …`); LANGUAGE.md [lines.constants] examples show a string constant without a type.
- **Guesses (1 marked):** height as one slider per sheet. Unmarked: `.edge(… scale: [1.0], offset: [0.0])` written in full; edge direction em to fu.
- **Strains (1):** top-level sliders need `84.0`, since `84` makes Param<int> ([settle.param-call] makes the field the place only for a literal in the field).
- **Handles:** frames declared only in comments: are `design.frame.em` and `narrow.frame.fu` legal before frames parse? Expects B003.
- **Page:** the task's tree does not place the face (`design`); expects S405 and is unsure whether a part with params all on `.controls` needs a cell.
- **Would change:** [wb.page-text] say whether every part needs a cell; [wb.handles] say how a comment-declared frame is named before frames parse; LANGUAGE [lines.constants] vs A034; MODULES [settle.param-call] say a top-level `param` takes its type from its literals alone.
- **Difficulty 3.** typeset.bench 55 lines; 1 GUESS, 1 STRAIN.
- **Rules:** unsure: wb.handles, wb.handle-miss, wb.frames, wb.page-text, wb.required-input, wb.log; the rest clear. Expects B003 on frames and S405 on the face.
