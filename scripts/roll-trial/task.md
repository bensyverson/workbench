# Your task: a piano roll

Build a **piano roll for a step sequencer**: a workbench in which a person sees a pattern of notes and edits it by hand. It is a Dialect package of your own design, in which a Program declares one pattern, with a runtime that moves through it. Then compose it with a glue and play it on the workbench page. It makes no sound.

## What it must do

- **A Program declares a pattern**: its length in beats, its tempo, the range of pitches it shows (two octaves or more), and its notes, each with a pitch, the beat it starts on and how many beats it lasts. A person should be able to read a Program and see the pattern.
- **The pattern is shown as a grid** of beats (across) by pitches (up), with each note as a bar over the beats it lasts. A person can tell which pitch a row is and where the beats group.
- **A click on an empty cell adds a note** there, one beat long. **A click on a note removes it.**
- **A person drags a handle on a note to change its length**, in whole beats, and sees the length follow the drag. This holds for every note, whether the Program wrote it or a person added it.
- **A playhead moves** along the beats while the workbench runs, at the pattern's tempo, and returns to the start at the end.
- **A long pattern scrolls.** A pattern of 64 beats or more does not squeeze into the picture: a person sees part of it at a readable size and can scroll to any part of it. The playhead and the notes stay where they belong as it scrolls.

Say under **Gaps** whether a change a person makes (a note added, removed or lengthened) ends up in the Program's text.

## Your hand-in

One package folder in your folder (named by your Dialect's `name`), with one or more example Programs listed in its manifest's `examples`, at least one of them a pattern of 64 beats or more. Beside it, `workbench.js`: a glue that composes one part of your package, wires what a person plays on the page to it, and shows its picture. And `REPORT.md`. `rules.md` says what else.

## What `./check.sh` does

It takes no argument: it checks your folder. It loads your package as the workbench page does (the manifest, the hashes, the imports, the modules, the data files), builds every example, and runs your manifest's tests if you wrote any. It plays each example alone on the page, then loads and plays `workbench.js`. It runs the kit's own check of your views, and then sends a seeded sequence of interactions made from your declarations to each example and to the glue. It fails on any diagnostic the kit or the page gives, on a package that declares nothing a person can play, on a picture that is not a view your package declares, and on a missing section of `REPORT.md`. Each problem prints with a fix, and `note:` lines say what it measured and what it could not run.

**It does not judge what your piano roll does, and it sees no pixels.** Whether a click adds the note, the handle drags, the playhead moves and the pattern scrolls is tried by a person, in a browser, from your hand-in. Check what you can yourself (your manifest's tests can play your inputs and read your state), and say under **The view** what you could not check.
