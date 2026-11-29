# Report: fluent client language

## 1. The design in ten lines

1. A client is one ES module whose default export is one chain: `page("Title")` then method calls.
2. Programs are declared with `.program(id, package, text)`. Text is a plain string or template literal with no interpolation.
3. Screen elements are declared by method, each with a unique id: `.editor`, `.show`, `.knob`, `.readout`, `.problems`, `.log`, `.transport`, `.time`, `.reset`, `.button`.
4. Program parts are named with a dot string: `"lead.cutoff"`, `"keys.played"`, `"mixer.a"`.
5. `.connect("from", "to")` wires outputs to inputs; kinds must match (event to event, value to value).
6. Knobs are one slider bound to one or more knobs. Several targets share one range and one control.
7. `.layout(...)` places every element exactly once, using `row`, `column`, `tabs` and `weight`. Nothing has pixel sizes.
8. `.start`, `.onBreak` and `.button` (with `send` and `set` actions) cover autostart, the broken-run screen and clicks.
9. Top-level code is limited to `const` strings for shared texts; any other statement is an error.
10. A checker reports coded errors and warnings in fixed words; the reference lists each code with its message.

## 2. Decisions

- **One chain, method-style, rooted at `page(title)`.** This is what the brief fixes. Layout uses plain function calls (`row`, `column`) because they are nested trees, not sequences; they count as further chains with no methods, which the brief allows.
- **Declare by method, reference by string.** Every element is its own call with an id. Other calls refer to it by that id. A writer can read the page top to bottom. I passed over a "current element" style (`.program(...).editable(false)`), because a small model would attach modifiers to the wrong thing after an intervening call. Options go in a plain object instead: `{editable: false}`, `{label: "..."}`, `{size: "large"}`.
- **Targets are `"program.name"` strings, not objects.** A string is the shortest thing to write, and the same form is used for knobs, outputs, inputs and the `connect` ends. An array is used where several targets must move together (`depth`, `zoom`). I passed over `program("lead").knob("cutoff")` because it needs a second chain per target.
- **Arrays for program lists, always.** `.editor(id, [..])`, `.problems(id, [..])`. A single program is still an array. One rule to remember, no exceptions. `.show` takes a single program and view because it always shows one view.
- **Editable is a flag on the program, not on the editor.** The teacher's text is read-only wherever it appears. This keeps the "cannot edit" fact in one place. I passed over a per-editor `{readonly: true}`, which would let the same program be editable in one place and locked in another.
- **One knob element may drive several programs' knobs.** This is the depth case. The checker requires the ranges to agree (E010). I passed over a separate "link" construct; a knob with several targets is already a link.
- **Events and values are checked by kind in `connect`.** Event to value, and value to event, are errors (E008). Unconnected event inputs are silent; unconnected value inputs are warnings (W001) because a missing value input is almost always a mistake, while a missing event input is normal (the pad and bass voices need no notes).
- **Layout is a tree of `row`, `column`, `tabs`, `weight`.** Equal shares by default, `weight(n, ...)` for emphasis. `tabs` is the one way the brief's "one shown at a time" fits. I passed over CSS-like grids, which a small model would get wrong, and sizes in pixels, which the brief does not need.
- **Every element is placed exactly once (E011, E012).** A missing place is an error and not a silent hide, so a writer cannot forget a control and not notice.
- **Programs are never placed.** They have no screen element. Putting a program id in layout is E022.
- **Transport is one element with three controls (pause/resume, step back, start over).** The brief says "a way to pause and step back". I kept the three actions together, because a writer who asks for transport wants all of them. Time scrubbing is separate (`.time`), since the classroom page asks for a slider and no buttons.
- **Time is a slider, not step buttons, when the brief says "slider".** Dragging back pauses the run. I chose not to auto-resume on dragging forward. This keeps the run state explicit.
- **Start state is "running" by default.** The player "starts running when the page opens"; the other clients are also fine running. A paused start is `.start("paused")`. I passed over a default of "paused", because the brief's one explicit start rule is the player's.
- **Broken runs: `.onBreak(message)` replaces the page.** The player needs "one line and nothing more". Without it, a broken run keeps the layout and shows the state in the transport and the cause in the log and problems. The replacement is a page-level fact, so it is a page method, not an element.
- **Button actions are `send` and `set`, as further chains.** This is the one place actions appear, and only in example 6. The brief did not ask for buttons that act, so I kept this small.
- **Element ids and program ids share one namespace.** A clash is one error, not two. Program names are never used as element names.
- **Messages carry the lists.** E005, E007, E029 and E030 list the valid names. The brief asks for messages the checker would print; a small model that gets "unknown knob, knobs are: cutoff, depth" can correct itself in one step.
- **Codes E026, E028 and E032 are unused and kept as gaps.** This keeps the numbers from shifting as the list grows. The reference says so.
- **Examples use `const` for repeated text.** The player repeats the synth's texts. A const is the only top-level statement allowed, and each is a string. I passed over putting the texts in a separate file, because each client must be one file.

## 3. What I guessed

- **The package grammars.** I did not see `plot`, `voice`, `keys` or `mixer`. All program texts in the examples are invented, and they only look plausible. Their names, keywords and syntax are guesses. The examples are valid against this language's shape, not against any real package.
- **Which knob, output, input and view names the packages declare.** I assumed: `plot` has knob `zoom`, output `area`, view `graph`. `voice` has inputs `note` (event), outputs `signal` (value), knobs `cutoff` and `depth`, view `face`. `keys` has output `played` (event), view `grid`. `mixer` has inputs `a`, `b`, `c` (value), output `mix`, knob `level`, view `meter`. Only the brief named these.
- **The package's knob range.** I assumed each knob declares a range and a default. The checker needs both (E010, W002).
- **What a step is.** "Step back" is one core tick. I did not know the core's tick size, so a plot's "moment" and a synth's "moment" may differ.
- **What the editor does when a program has a problem.** I assumed the editor marks problem positions inline, and that `.problems` lists them. The brief does not say the editor marks inline. The checker does not need it.
- **What happens when a text is edited while the run is moved back.** I assumed the edit is recorded at the current moment and replayed later. The reference says so, and it is the only way the core's determinism stays intact.
- **Whether the synth should show problems.** The brief lists the synth's controls and does not mention a problems list. I left it out of example 3 and example 5. The problems element exists, so adding it is one line.
- **Whether the page can show a program with no view.** I assumed a program with no `.show` simply runs, silently.
- **Event payloads.** I assumed an event carries a number, string or boolean. `send("lead.note", 60)` is a note number. The brief does not say what a `note` event carries.
- **Default labels.** I assumed the id with hyphens turned to spaces.
- **Sizes and weights.** I assumed equal shares unless `weight` is used, and that the "large" knob in example 5 is the same control with a bigger size, not a different widget.
- **Warnings are shown in the problems list of the page.** The brief does not say where warnings go. I assumed they appear with errors, marked by kind.

## 4. What the core must offer

Facts the language reads from the core or the packages, which the brief did not list:

- **Package declarations**, for every package the page uses: input and output names with kinds (value or event), knob names with range and default, view names. The checker needs all of these before it can say anything.
- **Program text**: the current text, the initial text, the editable flag, and replace-text as an action (for the editor, reset and edit).
- **Problems per program**: each with program id, line, column, and message. The checker's rules on text validity (not the language's) are the package's.
- **Latest value per value output**, and the list of outputs by name for readouts.
- **Knob value, range and default**, and a set-knob action.
- **Event send** to an event input, with a payload, from a click (`send`) and from a connection.
- **Connections**: add, and check for duplicate value sources.
- **Run state**: running, paused, or broken, with the cause when broken.
- **Pause, resume, step back one tick, start over, seek to time t** on the recorded timeline.
- **Recorded timeline bounds**: earliest and latest time, for the time slider.
- **Run log**: ordered entries.
- **Initial run state**: running or paused at open, used by `.start`.
- **Break message hook**: the core reports the broken state; the client decides whether to replace the page. This needs the core to say *that* the run broke, not only that it is in the broken state.
- **View mounting**: the client needs a way to put a package's view element into a slot. The brief says views are finished web elements; the mount API is not described.
- **Edit recording**: an edit at time t is recorded so replay repeats it.

## 5. What it cannot say

- **Conditions on values.** "Show the log only while `area` is above 0.5" cannot be said. Visibility is fixed at declaration.
- **Derived values.** "Show `area` times two" or "show the sum of two outputs" cannot be said. Readouts show one output as it is.
- **Overlays.** "Draw two programs' graphs on one set of axes" cannot be said. Each `.show` is one view in its own place.
- **Styling, sizes in pixels, colours, fonts.** Nothing of the kind is in the language. Shares are relative.
- **Keyboard shortcuts and gestures.** No way to bind keys to actions.
- **Loops, repeats and generated elements.** The page is written out in full. A list of twenty voices is twenty `.program` calls.
- **Per-program reactions to events from the page.** A button can send an event; it cannot say "when this event fires, do that".
- **Messages and help text.** No labels except the one `label` option; no description or help on any element.
- **Several pages or routing.** One page per file.
- **The time-slider position as a value.** A client cannot read or set the current time, so it cannot say "start at 3 seconds".

## 6. The hardest part

The names. A writer produces `"lead.cutoff"` or `"keys.played"` from the reference alone, but whether those names exist, and what kind and range they have, lives in package declarations the reference does not hold. A small model will invent `"voice.cutoff"`, or swap `"keys.played"` for `"keys.played_notes"`, and only the checker finds it. The mitigation is the message: E029 and E030 list the real names, so a retry is one step. But the first write is still a guess, and the cross-package rules (value ranges matching in a shared knob, one source per input, kinds matching in `connect`) cannot be seen by reading one file. A writer who has seen the packages' declarations would not need the messages. The reference could carry each package's names as a table, but then it stops being one page about the language and becomes a catalogue, and I did not write that catalogue because the brief did not give me the packages.

## 7. Difficulty

**3 of 5.** The language is small and fits in one reference page. The examples are short and check clean against the structural rules. The difficulty sits in the names and the cross-package rules, which the language cannot settle without the packages, and in the time semantics (what a step is, how an edit replays), which the brief does not define and the core must confirm.

## Verification done

- All six examples parse as JavaScript modules. I checked this by importing a copy of each as a `.mjs` file from a throwaway folder outside this directory, which I then deleted, so this directory holds only the deliverables. The checker was not kept.
- A mock run records each chain and checks, per DESIGN.md: unique ids (E004), every element placed once (E011, E012), no program in layout (E022), every editor, problems, show and connect name is a declared program (E005), no interpolation (E018), at most one `.onBreak` (E023). All six pass.
- **Not checked:** package names, knob names, kinds, ranges, view names, and program text validity. Those need the real packages, which I was not given. The examples are therefore correct in shape but unverified against any package.
