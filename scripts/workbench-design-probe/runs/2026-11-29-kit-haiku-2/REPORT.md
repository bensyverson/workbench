# Report

## 1. Difficulty

**3 of 5.** Every client fits or partly fits and `./check.sh` is clean, but the hardest part was that a Grammar cannot read the packages it names, so the package declarations are copied by hand and checked only by my own code.

## 2. The design in ten lines

1. A client is a `page("<name>")` Program. Its children are `program("<name>", "<package>")`, one per package instance; the package name is an `enumOf` of the four packages in `client.dialect.js`.
2. Each program has a required `text(...)` (its starting text), a required `editable(true|false)`, optional `reset(true|false)`, and `bind("<package knob>", "<page knob>")` to drive a package knob from a page knob.
3. The page declares `knob("<name>", { label, size? })` (a control on the page), `panel("<name>", …)` (something shown: an `editor` over programs, a `view` of a program, a `readout` of a value output, `problems` of programs, a `log`, or the `time` slider) and `wire(<program>, "<output>", <program>, "<input>")`.
4. `layout(…)` places the page as nested `row`, `column` and `tabs` of `panel` and `knob` cells.
5. `start("on open" | "paused")` is required; `broken("<one line>")` optionally replaces the whole page when the run breaks.
6. Each panel and each page knob is placed exactly once, by the kit (`ref(…, { use: "once" })`); a program's view is placed at most once.
7. Package names, knob names and port names are checked against `PACKAGES` in `client.dialect.js` (the one place the packages are written down).
8. Wires go from an output to an input of the same kind (value to value, event to event). A value input takes one wire.
9. A readout names a value output. A page knob must bind at least one package knob. A text sits in at most one editor. A reset needs an editable text. An editable text must be in an editor.
10. The Dialect is `defineDialect({ name: "client" })` with no lambdas and no run; all checks are in the Grammar's `check` functions.

## 3. Per client

1. **The usual**: fits.
2. **The usual, altered**: fits (problems and log in one `tabs` cell; readout of `area` beside the graph).
3. **A synth**: fits (one editor over five texts; faces stacked in a column with each cutoff beside its face; meter with level; grid across the bottom; time). Sizes and fractions are not stated.
4. **A classroom page**: fits (teacher text fixed, student text editable with reset; one zoom knob bound to both; one time slider; problems of the student only).
5. **A player**: partly fits. "The grid and the meter fill the page" is not said: the language has no fill or size for layout cells. "One large level knob" is said with `size: "large"`, which is my own option, not a kit key. "Starts when the page opens" is `start("on open")`. "Something went wrong and nothing more" is `broken(…)`, whose meaning (replace the page) is my decision.
6. **One of my own** (two students and a teacher, one zoom knob, the teacher's area readout, both students' problems): fits.

**A client my language cannot say:** a page where a value output sets a knob (for example, the zoom knob follows the teacher's `area`), since a knob is only ever driven by a person and bound to package knobs. Also a page with two independent runs, each with its own time slider, since the language has one run per page.

## 4. Decisions

- **Packages written down once, in `client.dialect.js` (`PACKAGES`).** Passed over: declaring each package inside each client (repeated in six files, and nothing checks the names across files).
- **Panel and knob names are program-wide.** The root layout must name them, and the kit says a ref outside a `within` instance is D011 (names.md), so names declared inside a program cannot be placed from the root. I did not test this; I took it from the docs. Passed over: scoping placement names per program.
- **Every panel and knob must be placed (`use: "once"`).** The kit then refuses a double placement (B018) and an unplaced panel (B019). Views use `atMostOnce`, because a package's program need not be shown.
- **Layout is a nested tree of `row`, `column` and `tabs`.** No fractions and no `stack`. Passed over: the kit's `split` with fractions, which lives in `defineUI`, which I did not use (see Gaps).
- **`start` and `editable` are required.** No defaults, so every client says whether it runs on open and whether a text can be typed in.
- **`log` and `time` take `enumOf(["run"])`.** A oneOf branch with no payload is refused (I probed `{ time: {} }`: B004, expected one of "run"). `enumOf(["run"])` is a workaround that reads oddly in every client.
- **Wires carry the port names as strings.** Port names are not names the kit can ref, so I check them in `check`. Passed over: `ref` on ports (not expressible).
- **A value input takes one wire; an event output may fan out.** The second is my rule (A005).
- **`broken` is optional and replaces the page with one line.** Clients that omit it show their usual panels on a break.
- **`reset` is a flag on the program, not a panel.** The button sits with its editor, so it cannot be placed separately.
- **`size` on a knob is my option, `"normal"` or `"large"`.** It is part of my language, not a kit key.
- **Program texts are placeholders** like `"(starting text of lead)"`. The package languages are not in the kit's docs, so I did not invent syntax for them.

## 5. Where the documentation misled me

- I did not get misled by a rule; I misread one. I assumed a Grammar's opening `name()` lands under the key `name`. record.md says: "A construct's opening arguments go under their `as`, else a `name(ns)` goes under `ns`". So the child's name is `record.program`, not `record.name`. The check passed only after I fixed this.
- API.md, "Seams" and "A check over a nested value": "(provisional: [the tree helpers draft](../project/2026-11-29-tree-helpers-draft.md))". That file is not in this folder, so I could not read the `ctx.nodes` design and did not use it.
- START.md: "To wire packages together, you write a glue program with `kit/compose`: see [compose/README.md](compose/README.md)". Not in this folder, as the task says, so I did not use wiring as the docs describe it.
- API.md, `defineUI`: "A UI has no `state` key (`U001`), and a Dialect with no `state` is `U013`." This means the UI layer needs a run's state, so I could not use it for a client with no run. I did not test this; I took it from the docs.
- I grepped `docs/kit/package/README.md` for "manifest" and "knob" but did not read it in full. It says a package's Dialect is loaded by `loadPackage` (kit/package), not by a Grammar.

## 6. What I guessed

- **Meaning of an editor with several programs**: it switches among them, like tabs.
- **Meaning of the log**: one run-wide log, not per program.
- **Meaning of `time`**: one slider and pause and step back for the whole run.
- **Meaning of `broken`**: the page shows only that line.
- **Meaning of `reset`**: returns the text to its starting text.
- **`start` values**: `"on open"` and `"paused"` only; I did not model a manual start.
- **Each package has exactly one view**, so `view(<program>)` needs no view name. True of the four packages in the task.
- **Knobs have no ranges in my catalogue**, since the task gives none. I did not check that a page knob bound to two packages' knobs has one range.
- **Problems and log are shown per program or per run** as the layout says; positions of problems come from the core.
- **Event inputs need not be wired** (a voice with no note input is fine).

## 7. Gaps

Smallest first. Each names the client that needs it and the smallest change.

1. **A payload-less choice in `oneOf`.** `{ time: {} }` is refused (B004). Needed by clients 1–6 (`time`, `log`). Smallest change: accept an empty object branch (or a flag shape) in a `oneOf`. Workaround in use: `enumOf(["run"])`.
2. **A Grammar cannot read the packages it names.** The packages' declared knobs, ports and kinds exist only in each package's Dialect (per `kit/package`'s `loadPackage`), and nothing lets a Grammar name them. Needed by clients 1–6 (A001–A004, A006). Smallest change: a Grammar option that takes a package's declared ports and knobs as read-only data. Workaround in use: the hand-written `PACKAGES` table, which can drift from the packages.
3. **Ranges and defaults of a package knob.** A page knob bound to two packages' knobs cannot be checked for one range, and a knob's default cannot be read. Needed by clients 3 and 4 (`depth` and `zoom`). Smallest change: the same as gap 2, with each knob's range included.
4. **Text in a package's own language cannot be checked here.** A program's text is opaque to my Grammar, so the problems list cannot be checked, and a bad text is not a refusal. Needed by all six. Smallest change: a package's Grammar is callable as a checker for its text (the kit's `kit/package` may already support this; I did not verify).
5. **A UI needs a run's state.** `defineUI` needs the Dialect's `state` (U013), so the kit's layout and controls cannot describe a client with no run. Needed by clients 1, 5 (layout sizes, fill). Smallest change: allow `defineUI` on a Dialect with no `state` for the layout and controls only. I did not try it; the docs say it is refused.
6. **Ref to a per-program name from the root.** My placement names are program-wide because a root layout cannot name a per-program name (names.md: D011). Needed by clients 3, 4, 6 (`leadFace`, `teacherGraph`). Smallest change: a `ref` from the root to a `within` name, counted per program instance. Untested.
7. **Port names are not refable.** Port names are strings, so I could not make "one wire per value input" a `use`-once check (A005), and wrong-kind wires are my checks (A002, A003). Needed by clients 3, 5. Smallest change: refs into a construct's port names.

## 8. What the core must offer

- The run's status: running, paused, broken; plus `start` (on open or paused) and `broken` (replace the page).
- Time: the current instant; move back and forth; step back; pause; resume.
- Each program: its text; replace it; restore the starting text (`reset`); its problems with positions; editable or not.
- The run's log.
- Each knob's value: get and set; the page knob's binding to package knobs.
- Each value output's latest value (for readouts).
- Wires: value to value, event to event, with an event output reaching several inputs.
- Each package's view, given its state.
- Events: a keys program's `played` delivered to the lead voice's `note`.
- Package declarations: knob names and ranges, ports and kinds, the one view.

## 9. What it cannot say

- Knob ranges, defaults, and whether two bound knobs share a range.
- A value output that sets a knob (a person drives knobs; nothing drives them from an output).
- Two runs on one page, each with its own time slider.
- Size or fill: "the grid fills the page", fractions between panels, or a stacked overlay of two views (I used a column).
- Which view of a package to show when it has more than one (all four packages have one).
- A log filtered to one program.
- Conditional display: show the editor only while the program has problems.
- The content of a text, and whether it is valid in its package's language.
- A wire from a program to itself is refused only because the package has no matching port (plot has no input), not by a rule of its own.
- A value input left unwired, or an event input with no source: both are legal.
- Two time sliders on one run: legal, though one would do.

## Checks I ran

- `./check.sh` with the six examples: no violations (exit 0).
- 27 temporary probes in `examples/zz-*.js`, each with one deliberate mistake. Each fired a message: B003, B002, B004, B005, B018, B019, A001–A009. I removed the probe files afterwards; the six examples are the only files in `examples/`.
- `check.sh` logged each run to `log.jsonl`.
