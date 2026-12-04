# The third task: port the playground's calculator evaluator to Bench

Translate these JavaScript modules into the draft of Bench you were given, as one file. The rules are the same as in `task.md`: keep the behavior, use only what your draft gives you, change the shape only where you must, mark every `GUESS`, `DIFFERS` and `REWRITE` line, and give every top-level declaration full types.

## The source

Read both in full:

- `examples/gallery/playground/langplay/evalkit.js`: port the whole module (`Fail`, `fail`, `kidsOf`, `kidOf`, `needKid`, `line`, `guarded`, `oneLine`).
- `examples/gallery/playground/langplay/eval-calc.js`: port `evaluateCalc` and `run`, **without the stack code**. Leave out the `compileCalc` import, and in `evaluateCalc` leave out the `head` line about stack-machine code and the `try` block that follows it. Keep the `value` line.

The playground is a tool for designing small languages. A grammar parses a program's text into a tree, and an evaluator walks the tree by rule name. This evaluator runs a tiny calculator language: `let` bindings, one-line functions, `+ - * /`, `^` as a power, and the built-ins `sqrt`, `min` and `max`.

## The types you need

- A **node** has `r` (the rule name, a string), `s` and `e` (where its text starts and ends in the program, as indexes into the text), and `k` (its child nodes, a list of nodes). The text's indexes count UTF-16 code units, as JavaScript's `slice` does.
- A **line** has `kind`, one of `head`, `value`, `text`, `dim`, `warn`, `bad` or `code`, and `text` (a string).
- A **result** has `ok` (a boolean), `message` (a string, present only when not ok), `lines` (a list of lines) and `value` (a string, present only when ok).
- `evaluateCalc` takes the root node and the program's text, and returns a result.

## What to keep exactly

- Every message string, character for character, including the plural in "takes 1 argument" against "takes 2 arguments".
- The limits: more than 200,000 evaluation steps, and calls nested deeper than 120, each fail with the original's message.
- The value printed in `value = …` and returned in the result, including how a whole number and a negative zero print.
- Where the original catches a stack overflow (`RangeError`), keep the closest behavior your draft allows, and mark it.

## What to hand back

Write `calc.bench` in the output folder your brief names. Give your report as your final message, with the eight sections `task.md` describes.
