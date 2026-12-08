# Control tasks: the rules and what to hand back

Each task asks you to write one file in Bench: a Program (a design, a patch) and the Controls that a person plays to change it, over a fixture package already in your folder (`packages/`). A person plays a Control on a form the page draws for you; the page then edits the Program's own text where the Control says. What you write, what the checker says about it, what the check script's play of every Control finds written, and your report are the data.

**What the check script can and cannot say.** It runs the checker on your file, then plays every Control of the page's generated form with a value inside its range and reads, from the text the page would commit, **where each write landed and in what form** (a whole number for a whole-number place, a fraction for a float one, a member, a bool, a text, a component of a position). It checks what the form shows for a choice, and it calls each of your views on two states to read the clicks they send, so a value computed from state must be computed. It does not judge how the form looks, a Control's kind, or the order of anything. **A passing script does not say your file is the best the pages allow; your report is the data**: what you wrote, what surprised you, and where the pages misled you or left you guessing.

## The rules

1. **Use only what `LANGUAGE.md`, `MODULES.md` and `VIEWS.md` give you.** Where they don't say how to do something, choose the most natural spelling, and mark the line `// GUESS: <what you assumed>`. The check script prints a `NOTE` when your file has no GUESS or STRAIN line at all; that is expected, not a finding, when you guessed nothing.
2. **Where they force a shape you find awkward**, write it their way and mark the line `// STRAIN: <what you wanted to write instead, and why>`.
3. **No string may stand for a type, a name, a field, a place or a Control.** A string is for text a person reads, or data that is text.
4. **A view decides nothing**: a choice a person makes in a view is a Control's record. A click that changes the Program plays a Control; it does not compute a replacement text.
5. **No JavaScript and no custom element.**
6. **Placeholders in the pages' snippets, like `<field>` and `<B>`, are filled from your package and your task**, never copied.
7. **The packages in your folder exist already.** `use` them; don't write or change them (`view` is built in, and so is the fixture's package folder).
8. **Write only the one file your task names**, plus scratch files named `scratch-<anything>.bench`. The check script writes and deletes a `zz-drive.bench` in your folder: leave it alone.

## How you work

Write your file, then run the check script your brief names on your folder, until it prints `all passed`. Count every run. The script runs `wb bench check` on every other `.bench` file of your folder and on yours; then plays each Control and runs each view.

You may run the checker yourself: `wb bench check <file>` (`--json` gives each finding's code); `wb bench run <file> <function> '<json args>'` calls one function. Run it from inside your folder.

When a message misleads you, write down what it said and what you did, before you fix it. A passing script is not the finish: the whole task must be written, every Control and view it describes.

## What to hand back

The one file your task names, and your report as your final message, in exactly these sections:

1. **Runs:** how many times you ran the check script, and for each run one line: the number of checker findings printed, the number of script findings, and what you did next.
2. **Misleading diagnostics:** for every message that sent you the wrong way or cost you a run: its code and text as printed, what you took it to mean, what was actually wrong, and what the message should have said.
3. **Fixes you wished the checker had offered:** each place you could see the repair but the message did not name it.
4. **Guesses:** each GUESS, what in the pages would have settled it, and, if you could test it, whether the checker settled it.
5. **Strains:** each STRAIN.
6. **What you reached for first:** every spelling you wrote, or nearly wrote, from another language or framework (React state, HTML forms, a callback, SwiftUI bindings, JavaScript), which one, and what the checker said.
7. **Where each Control writes:** for every Control, how you decided what it plays and where it writes, and how you were sure the place was the right one (a list's item, a record's field, a parameter). Anything you could not say.
8. **Whole numbers and fractions:** where a whole number met a float place, or the other way, in a Control, a click or a literal; what the checker said; how you wrote the repair; a value that must stay in a range.
9. **The choice's labels:** how you named each option, what the page showed, and what you expected.
10. **Clicks that play a Control:** how you wrote a click that plays a Control with a value computed from state, and what in the pages told you how.
11. **What the check script's play found:** read its `PLAY` lines. Did each write land where you meant, in the form you expected? Anything the form did that you did not expect.
12. **What you would change** in `VIEWS.md`, the `view` package, `MODULES.md` and `LANGUAGE.md`, most important first.
13. **Where the docs misled you:** each passage that said one thing and the checker or the play another, with its rule id (`[control.…]`, `[path.…]`, `[gesture.…]`, `[range.…]`, `[case.…]`) and what would have helped; then, for each rule id you relied on, one line `<id>: clear | misled | missing | unsure`.
14. **Difficulty**, 1 (easy) to 5 (very hard), and one sentence why; then **Counts:** lines in your file, and the number of GUESS and STRAIN lines.
