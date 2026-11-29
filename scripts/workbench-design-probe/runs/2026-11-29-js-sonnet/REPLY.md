**Difficulty: 2 out of 5.**

**The hardest part** was deciding how much happens without the writer saying it. The clients stay short only because replay, editing while back in time, text with problems, a broken run, stretching and tab titles all have fixed answers. Each answer is a guess about a core I haven't seen, and a writer can't override it from inside the language. The player shows this best: it displays no text, so a bad program file has to count as "broken", or the page would just sit there silent. I've listed that as something the core must offer. A smaller trap came from the JavaScript notation: `const keys = program(keys, …)` is an error, so packages must be imported as `keysPackage`.

I wrote `DESIGN.md`, `REPORT.md` and `examples/1.js` to `6.js` in the study folder. All six examples pass Node's syntax check. Nothing beyond syntax is tested, since there is no reader, core or package to run them against.
