# View tasks: the rules and what to hand back

Each task asks you to write one file in Bench: the views, panels and Controls of a package, per `VIEWS.md`, over a fixture package already in your folder (`packages/`). What you write, what the checker says about it, what the check script's run of your views returns, and your report are the data.

**VIEWS.md is a spec that is mostly not built yet.** Its "What does not check yet" section says what stands in today: a view is a top-level `pub fn <name>(st: <State>, p: <Program>, v: View) -> Node` (a panel returns `Box`), a framed view ends that line with `// @ <F>` and its frame's extent is a top-level `pub fn <F>Extent(st: <State>, p: <Program>) -> Extent`, a Control is a top-level `pub let <input> = Control().<kind>(…)`, a target is written as the path it will be, and the `ui` block is not written. Write those stand-ins, not the `ui` block. Where the spec and the stand-ins disagree, the stand-in is what checks today: say so in your report. VIEWS.md names files you may not read (the JS kit's API.md, native design notes, the plan): don't look for them; where its text leans on one, that is a finding.

**What the check script can and cannot say.** It runs the checker on your file, then runs each of your views on the fixture's states and prints, per view and state, the nodes returned and the gestures found. It fails on a checker finding, a view that traps, a view that returns nothing to see, a task element that the nodes do not show (a handle per surface, a click per row or node, the error marked, a deeper tree for a deeper source), and the part of the render check it can read off the nodes: the frame rules (W007: `at:` or a Grip in a view with no frame, a framed view's root, a `.text` not lifted) and a prop on a box that does not take it (G002). It does not judge the rest of the render check (an attribute on the wrong tag, a bound input narrowed outside its target) or whether a path can be written back. **A passing script does not say your views are right, and your report is the data**: what you wrote, what you expect the render check and the paths to accept or refuse, and where `VIEWS.md` misled you or left you guessing.

## The rules

1. **Use only what `LANGUAGE.md`, `MODULES.md` and `VIEWS.md` give you.** Where they don't say how to do something, choose the most natural spelling, and mark the line `// GUESS: <what you assumed>`.
2. **Where they force a shape you find awkward**, write it their way and mark the line `// STRAIN: <what you wanted to write instead, and why>`.
3. **No string may stand for a type, a name, a tag, an attribute, a field, a Control or a target.** A string is for text a person reads, or data that is text (a label, a source).
4. **A view decides nothing** (`[render.decides-nothing]`): a choice a person makes in a view is a Control's record that the package's `step` keeps. You cannot change the fixture package, so you only send to the Controls its `step` already takes; say in your report if the task needed one it lacks.
5. **No JavaScript and no custom element.** A view is Bench returning typed nodes (`[ui.unlowered]`).
6. **Placeholders in VIEWS.md's snippets, like `<view>` and `<State>`, are filled from your package and your task**, never copied.
7. **The packages in your folder exist already.** `use` them; don't write or change them (`view` and the fixture).
8. **Write only the one file your task names**, plus scratch files named `scratch-<anything>.bench` if you want them. The check script writes and deletes a `zz-drive.bench` in your folder: leave it alone.

## How you work

Write your file, then run the check script your brief names on your folder, until it prints `all passed`. Count every run. The script runs `wb bench check` on every other `.bench` file of your folder and on yours; then runs each view.

You may run the checker yourself: `wb bench check <file>` (`--json` gives each finding's code); `wb bench run <file> <function> '<json args>'` calls one function (a view needs a state and a Program, so it is easier to let the script drive them). Run it from inside your folder.

When a message misleads you, write down what it said and what you did, before you fix it. A passing script is not the finish: the whole task must be written, every view, handle, click and mark it describes.

## What to hand back

The one file your task names, and your report as your final message, in exactly these sections:

1. **Runs:** how many times you ran the check script, and for each run one line: the number of checker findings printed, the number of script findings, and what you did next.
2. **Misleading diagnostics:** for every message that sent you the wrong way or cost you a run: its code and text as printed, what you took it to mean, what was actually wrong, and what the message should have said.
3. **Fixes you wished the checker had offered:** each place you could see the repair but the message did not name it.
4. **Guesses:** each GUESS, what in the pages would have settled it, and, if you could test it, whether the checker settled it.
5. **Strains:** each STRAIN.
6. **What you reached for first:** every spelling you wrote, or nearly wrote, from another language or framework (HTML, JSX, React, SVG's own syntax, D3, SwiftUI, CSS, JavaScript), which one, and what the checker said.
7. **Nodes and attributes:** how building elements felt (`el`, the closed `Tag` and `Attrs`, colors, keys, text), including a recursive view and a list of children you build.
8. **Frames and units:** the framed view (geometry in frame units, everything else in pixels, `at` for what is lifted out), the extent function, and anything about where a number is millimeters and where it is pixels that you had to guess.
9. **Gestures, Controls and targets:** how deciding what each element sends felt: a Grip's kind, axis and target; a click that sends a Control a record; a native control bound to a Control; the target written as a path; which Control and which record each uses, and anything you could not say.
10. **Panels:** if you wrote one, boxes, props, sizes, a table and its rows; if you did not, why not.
11. **Total views:** each place a view could trap (an index, a missing tree, an empty list) and how you handled it.
12. **What you would change** in `VIEWS.md`, the `view` package, `MODULES.md` and `LANGUAGE.md`, most important first.
13. **Difficulty**, 1 (easy) to 5 (very hard), and one sentence why; then **Counts:** lines in each file you wrote, and the number of GUESS and STRAIN lines.
14. **`VIEWS.md`, rule by rule:** for each rule id (`[ui.…]`, `[node.…]`, `[attr.…]`, `[land.…]`, `[path.…]`, `[gesture.…]`, `[grip.…]`, `[control.…]`, `[panel.…]`, `[render.…]`) you relied on or looked for, one line: `<id>: clear | misled | missing | unsure`, and for the last three, what you read, what you did and what would have helped. Then **what you expect the render check and the paths to say about your file**: for each place you are unsure the file is right, which finding (by `VIEWS.md`'s code table: W007, W009, W012, H011, G002, and so on) you expect, or `none`. This is the prediction the render check will later be compared with.
