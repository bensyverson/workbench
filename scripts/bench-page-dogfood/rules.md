# Page tasks: the rules and what to hand back

Each task asks you to write one file in Bench that uses a draft the kit has not built: **actions** (`lens`, `peg`: a button of a package's `ui` block that makes a file or an edit to the Program's text, per VIEWS.md "Actions (draft)") or **audio out** (`fm`: a part that fills a block of samples at each step, per MODULES.md "Audio out (draft)" and WORKBENCH.md `[wb.audio]`). What you write, what the checker says about the rest of your file, and your report are the data. A draft is written to be argued with: where it is awkward or silent, say so.

**Nothing in the drafts parses yet.** Today `wb bench check` refuses, and those refusals are expected, not yours to fix (the check script prints them as EXPECTED):

- the `action` entry of a `ui` block (A084, "`action` is no entry of a `ui` block"): the checker drops the entry, so **the body of an action is not checked at all**;
- the names the drafts add to the `view` package: `Gives`, `Step`, `edit` (A005, "`view` has no …"), and `Gives`, `Step`, `Edit` as types (A002);
- the audio clock: `.audio(rate: …, block: …)` is no case of `Clock` (A033), and `Mono` and `Stereo` are no types (A002).

Write all of them as the drafts say. The checker cannot see inside an action or a step that uses them, so **keep each decision in a plain function** (a `fn` of your file, which checks like any other) and let the action or the step only call it: the draft's own snippets do (`<helper>(st, p)`). A finding on a line that uses an unbuilt name may be fallout from it (the script says PROBABLE FALLOUT); a finding on any other line is REAL. Say in your report which findings you took for fallout.

## The rules

1. **Use only what the five pages give you** (`README.md`, `LANGUAGE.md`, `MODULES.md`, `VIEWS.md`, `WORKBENCH.md` of `kit/bench/`). Where they don't say how to do something, choose the most natural spelling, and mark the line `// GUESS: <what you assumed>`.
2. **Where they force a shape you find awkward**, write it their way and mark the line `// STRAIN: <what you wanted to write instead, and why>`.
3. **No string may stand for a type, a name, a field, a port or a path.** A string is for text a person reads, or data that is text: a file's name, its media type, a line of the file's body.
4. **An action or a step is Bench.** No JavaScript, no host call, no custom element. Everything a task asks for must be doable with what the pages give; where it is not, say what was missing and do the nearest thing the pages allow, marked `// STRAIN:`.
5. **Placeholders in the pages' snippets, like `<action>`, `<State>` and `<B>`, are filled from your fixture and your task**, never copied. A name the task gives in words is for you to spell.
6. **A fixture package in your folder exists already.** `use` it; don't write or change it. A task with no fixture asks you to write the whole package in your one file.
7. **Write only the one file your task names**, plus scratch files named `scratch-<anything>.bench` if you want them (a scratch file may copy a plain function out of your file to try it with `wb bench run`).

## How you work

Write your file, then run the check script your brief names on your folder, until it prints `all passed`. Count every run. The script checks every other top-level `.bench` file of your folder (the kit's), then your file: it sorts the checker's findings into EXPECTED, PROBABLE FALLOUT and REAL, fails on a REAL one, and fails when your file lacks something the task asks for (it looks for the shape of the entry, not for what it does). **A passing script does not say your file is right**: it says only that the part the checker can read is clean. So read your file against the task and the drafts once more at the end, and report what you expect the built checker to accept or refuse (section 13).

You may run the checker yourself: `wb bench check <file>` (`--json` gives each finding's code); `wb bench run <file> <function> '<json args>'` calls one function. Run it from inside your folder.

When a message misleads you, write down what it said and what you did before you fix it. A passing script is not the finish: the whole task must be written, every action, input, voice and output it describes.

## What to hand back

The one file your task names, and your report as your final message, in exactly these sections (write "not asked" for one your task does not touch):

1. **Runs:** how many times you ran the check script, and for each run one line: the number of EXPECTED, PROBABLE FALLOUT and REAL findings, and what you did next.
2. **Misleading diagnostics:** for every message that sent you the wrong way or cost you a run: its code and text as printed, what you took it to mean, what was actually wrong, and what the message should have said. Include the script's sorting, if it misled you.
3. **Fixes you wished the checker had offered:** each place you could see the repair but the message did not name it.
4. **Guesses:** each GUESS, what in the pages would have settled it, and, if you could test it, whether the checker settled it.
5. **Strains:** each STRAIN.
6. **What you reached for first:** every spelling or idea you wrote or nearly wrote from elsewhere (a callback or promise, a Blob download, a progress event, a Web Audio node graph, `AudioWorkletProcessor`, a Python or JavaScript CSV or JSON library, a MIDI library, a game loop), which one, and what you did instead.
7. **The declaration:** how writing the entry (`action …` in the `ui` block) or the audio clock and output (`.audio(…)`, `Mono` or `Stereo`) felt: its shape, its label, its parameters, where the page told you what a name was and where you guessed.
8. **What it receives and cannot read:** for an action, `st`, `p`, the work record; what you wanted from the run that `[action.cannot-read]` refuses (an input log, the time, another part), and how you got it from the state instead. For audio, what a step receives and writes (`t`, an input list, the output's lists) and what you wanted that it does not give.
9. **What it gives:** for an action, `Gives`'s four cases, a file's name and media type, a number's text in a file, `.nothing`, and `edit(<target>, <value>)` with its path and range; for audio, the sample's value, silence, clipping and a block of the wrong length.
10. **Slices, time and latency:** for an action, whether you used slices, what you kept in the work record, how big a slice is, progress and Cancel; for audio, the block you chose and why, the rate, the number of voices, a key's delay (`[audio.inputs]`, `[audio.ring]`), and what T means to your voices.
11. **Total and safe:** each place an action or a step could trap or give the wrong thing (an index, an empty list, a recursive tree, a nan, an overflowing count, a block of the wrong length) and how you handled it.
12. **What you would change** in `VIEWS.md`, `MODULES.md`, `WORKBENCH.md`, `LANGUAGE.md` and the drafts' types, most important first.
13. **Difficulty**, 1 (easy) to 5 (very hard), and one sentence why; then **Counts:** lines in each file you wrote, and the number of GUESS and STRAIN lines.
14. **The drafts, rule by rule:** for each rule id in plain brackets (`[action.…]`, `[audio.…]`, `[wb.audio]`, and any other rule you relied on or looked for) one line: `<id>: clear | misled | missing | unsure`, and for the last three, what you read, what you did and what would have helped. Then **what you expect the built checker and run to say about your file**: for each place you are unsure it is right, which finding (by the drafts' own codes: H011, H012, H013, N006, N025, S122, S201, A…) you expect, or `none`. This is the prediction the build will later be compared with. For `fm`, also write the one line of a workbench file that would make your part's output the workbench's sound (`[wb.audio]`), and what you expect the checker to say of it.
