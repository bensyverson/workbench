# The rules

## What you hand in

| What | |
|---|---|
| any package your task asks you to write | one folder each, beside the composing files, laid out as `docs/kit/package/README.md` says, its folder named as it is imported. Run `./hash.sh <folder>` after any change to its files |
| `play1.js`, `play2.js`, `play3.js` | the three files of `task.md`, each a file a person opens, in your folder's top level. Each imports the packages by their folder names |
| `REPORT.md` | your report (below) |

## The rules

- **R1. Only what the pages say.** Every key, helper and call is one a page under `docs/` names. Don't read the kit's source (the folder `check.sh` runs it from) and don't invent API. A link in a page that leads to a file you were not given is not yours to follow: if you needed it, say so in your report.
- **R2. Don't change the packages you were given**, unless `task.md` says you may.
- **R3. How you write it is yours to choose.** Judge by what a person and a small AI model would write correctly and read easily. No way is the expected one: if the obvious way in the pages was worse here and you did it another way, that is a useful answer; say so.
- **R4. Check your work.** `./check.sh` checks your packages and plays the three files; `./check.sh <file>.js` plays one file, which is how to try a mistake. A play prints what the kit found and which parts ran. A clean check does not show that your files do what the task says: that is yours to judge.
- **R5. The report.** `REPORT.md` has these headings, each as written here, in order:
  1. **Difficulty**: 1 (trivial) to 5 (could not do it), with one sentence why
  2. **What the languages send and take**: each thing one language gives another or takes from one, how it is declared, what you tried first, and why you settled where you did
  3. **Deliveries**: for each file, each line that makes something reach another Program, and why you wrote it that way
  4. **Facts about another Program**: each thing your code needed to know about another Program, where it read it, and whether it could
  5. **Where the pages made me guess**: the sentence or snippet, quoted, and what you guessed. Include pages that misled you and messages that did not say what to write
  6. **What I wanted to write and could not**
  7. **Who is in control**: anything that happens when your files run that no line of them states, and anything their author could not change by editing one line
  8. **Mistakes refused**: for each mistake `task.md` lists, what refused or reported it (copy the message), or why nothing can. Then delete the wrong files you wrote to try them
