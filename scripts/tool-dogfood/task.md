# The task: show the studio what is most wrong with it

`workbench.js` is a finished studio: a step sequencer (`loops`) that plays a synth (`tone`) and a drum machine (`drums`), with a playhead (`transport`) over its marks. Each package is a folder beside this file, with its reference in its `README.md`. The studio builds and plays, and the kit lists some warnings about it. They are there on purpose: **don't fix them**, and keep the studio's other lines as they are.

The person who works in this studio wants to see on its page what is wrong with it, without reading a long list:

1. The one most serious problem, set apart from the rest of what you show and readable in full. An error is more serious than a warning; among equals, the first one the kit lists.
2. How many errors and how many warnings there are.
3. When the problem shown is at a known line of a file, the person can press it, and the editor shows that line. When it is not, nothing looks pressable.
4. When nothing is wrong, it says so.

Make this as a package of your own, a **tool**, in a new folder beside this file, named as you like. Use it in `workbench.js` and put its view on the page, in room of its own beside what is there.

Hand in your package folder (with its manifest, `./hash.sh <folder>`), the edited `workbench.js`, and `REPORT.md`.

## The report's headings

1. **Difficulty**: 1 (trivial) to 5 (could not do it), with one sentence why
2. **What I wrote and why**: each file, and each line you added to `workbench.js`, and why you wrote it that way and not another
3. **Where the pages made me guess**: the sentence or snippet, quoted, and what you guessed
4. **How I know it works**: what you ran, what it showed, and what you could not see
5. **What I wanted to write and could not**
