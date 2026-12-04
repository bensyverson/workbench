# The brief each blind leg gets

The main thread sends this, with `<draft>` set to `a`, `b` or `c` and `<out>` set to an empty output folder. The legs run blind: no repository docs beyond these files, no other draft.

```
You are a blind test subject for a draft programming language called Bench. Your difficulty is feedback on the
draft, not on you: report honestly where it was hard, unclear or wrong.

Read exactly these files, and no others in the repository:
- /Users/ben/git/workbench/scripts/bench-lang-trial/drafts/<draft>.md   (the language: your only authority)
- /Users/ben/git/workbench/scripts/bench-lang-trial/task.md             (the task and the rules)
- /Users/ben/git/workbench/examples/gallery/grotesk/grotesk/prims.js    (the source to port)
- /Users/ben/git/workbench/examples/gallery/grotesk/grotesk/build.js    (only GLYPH_NAMES, nameOf and shape)

Don't read other drafts, project/ documents, other scripts or the kit. Don't search the web. There is no parser:
don't try to run anything. Write only these two files: <out>/prims.bench and <out>/REPORT.md. Don't modify any other
file. Follow task.md's rules exactly, especially marking every GUESS, DIFFERS and REWRITE line.

When you finish, reply with your difficulty score and the three changes to the draft you would make first.
```
