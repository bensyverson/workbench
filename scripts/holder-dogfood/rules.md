# The rules

## What you hand in

| File | What |
|---|---|
| `lang.dialect.js`, `lang.grammar.js` | your Dialect and Grammar, as `docs/kit/START.md` teaches |
| `lang.runtime.js` | the part of your runtime that sends or takes anything through a port, or reads what another Program gave it. The rest may be a comment. If your language has no runtime, say why in the report |
| `examples/1.js` to `examples/3.js` | the three files of `task.md` |
| any other file `task.md` asks for | as it says |
| `REPORT.md` | your report (R4) |

## The rules

- **R1. Only the kit's API and the draft's.** Every key and helper is one `docs/kit/` or `draft-api.md` names. Don't read the kit's source and don't invent API. You do not write the other languages `task.md` describes: import their builders as it says.
- **R2. How you write it is yours to choose.** What your language sends and takes may be ports fixed in your Dialect, ports that follow the Program, names in text that your own checks resolve, or a mix. What a check of yours knows about another Program may come from anywhere the pages and the draft let a check read. A delivery between Programs may be written any way the pages and the draft allow. Choose what you judge a person and a small AI model would write correctly and read easily. No choice is the expected one, and "the draft's way was worse here, so I wrote it the old way" is a useful answer.
- **R3. Nothing can be run.** There is no checker, because the draft is not built. Check your files against the pages by reading. Where a page or the draft does not settle something, decide, and say so in the report.
- **R4. The report.** `REPORT.md` has these sections, in order:
  1. **Difficulty**: 1 (trivial) to 5 (could not do it), with one sentence why
  2. **What my language sends and takes**: each port, whether it is fixed or follows the Program, what you tried first, and why you settled where you did
  3. **Deliveries**: for each file that makes Programs work together, each line that delivers something, and why you wrote it that way and not another
  4. **Facts about another Program**: each thing a check or a runtime of yours needed to know about another Program, where it read it, and whether it could
  5. **Where the draft or the pages made me guess**: the rule or snippet, quoted
  6. **What I wanted to write and could not**
  7. **Who is in control**: anything that happens when your three files run that no line of them states; and anything their author could not change by editing one line
  8. **Mistakes refused**: for each mistake `task.md` lists, what refuses it (the kit, the draft's rules, or a check of yours), or why nothing can
