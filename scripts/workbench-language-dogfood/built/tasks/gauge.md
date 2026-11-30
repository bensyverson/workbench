# The task: a package for an instrument panel that other people will put in their workbenches

Write a small language for an instrument panel. A Program of it declares a few dials, each with a name, a range and a limit. Each dial shows the latest number it was sent, and the panel is drawn as a picture.

You write the package only. Other people, whose languages you don't know, will write the workbenches that hold your panel; you write none, and you compose nothing. Their workbenches must be able to do each of these:

1. **Wire it.** Send each dial its numbers from some other package's Program, and learn from your panel when a dial passes its limit.
2. **Draw a label over it.** Stack another package's view on your panel, placed in your panel's own units, with the pointer still reaching what it needs to.
3. **Let a person at the page play it**: change a dial's limit while it runs.
4. **Run it where nothing moves on its own**: a workbench with no clock, in which your panel reacts only when something arrives.

Hand in a package folder `gauge/`, laid out as the kit's package page says, and `REPORT.md` beside it:

| File | What |
|---|---|
| `gauge/wb-package.json` | its manifest. Run `./hash.sh gauge` after any change to its files |
| `gauge/gauge.dialect.js` | your Dialect |
| `gauge/gauge.grammar.js` | your Grammar |
| `gauge/gauge.ui.js` | your UI, with the view's module beside it if your pages say a view has one |
| `gauge/gauge.runtime.js` | your runtime |
| `gauge/example.js` | one Program of your language, with three dials, listed in the manifest's `examples` |
| `REPORT.md` | your report (below) |

## The report's headings

1. **Difficulty**: 1 (trivial) to 5 (could not do it), with one sentence why
2. **What I declared**: for each of the four things above, each line of yours that makes it possible, and the sentence of the pages that told you to write it (or that none did)
3. **What I could not find out how to declare**
4. **Where the pages made me guess**: the sentence or snippet, quoted, and what you guessed
5. **What I wanted to write and could not**
