# Report

## 1. The design in ten lines
1. A client is imports, consts and one `export default client({ page, wires, start, broken })`.
2. `program(package, { name, file })` makes a running program; all of them share one clock.
3. Its members are named by kind: `p.input.x`, `p.output.x`, `p.knob.x`, `p.view.x`.
4. `wire(output, input)` connects programs; the list sits in `wires`.
5. Layout is `row`, `column`, `panel`, `tabs`; there are no sizes or styles.
6. Editors and views stretch; everything else takes the room it needs.
7. Elements: `editor view problems log knob readout sendButton resetTextButton restartButton runControls timeSlider`.
8. A list in `knob([...])` or `sendButton([...])` means "all of these".
9. There is no state, callback or condition: behaviour such as replay or marking problems is built in.
10. The file is restricted to declarations, so a checker can name every mistake with a line and a fix.

## 2. Decisions
| Decision | Passed over | Why |
|---|---|---|
| Declarations only: no functions, loops or spread | Free JavaScript that builds the tree | One way to write each thing; readable; errors point at a line. Cost: the synth repeats itself. |
| Members grouped by kind (`p.knob.zoom`) | Flat `p.zoom`; strings `"curve.zoom"` | No name clashes; the reader sees the kind; strings would be a small second language. |
| Packages imported as `xPackage` | `import keys from "keys"` | `const keys = program(keys, …)` is a JavaScript error, and writers will name programs after packages. |
| Program text lives in a `file` | Text in a template string | The brief bans a second language in strings; files get their own highlighting and line numbers. |
| Every `program()` runs | A `programs: [...]` list | A list can only disagree with the file. |
| Shared knob is `knob([a, b])` | A separate `linkedKnob`, or knob-to-knob wires | Needs no new noun; a link without a control was not asked for. |
| `tabs` is general | An `editorSwitcher` and a separate problems/log switch | One construct covers both the synth editor and client 2. |
| No sizes; stretch rule by element type | Flex weights, widths, CSS | Small models get these wrong, and six clients did not need them (the synth's proportions are only what the rule gives). |
| `readOnly` on the editor | Locking the program | It reads where the person meets it. Two editors of one program could disagree; accepted. |
| `broken` is a string | An element tree for the failure screen | "One line and nothing more" is all that was asked. |
| `start` defaults to running | Paused | The brief promises a live result. |
| Wire loops are an error | One-step delay on loops | A hidden delay is hard to reason about. |
| Problems keep the last good text running | Break the run | Typing must not stop the page. |

## 3. What I guessed
- Program texts are separate files; I did not write them, nor check any package's real names beyond the brief's.
- A note event's data is something like `{ pitch: 60 }` (client 6). This is invented.
- `voice` value outputs can be shown as text in a readout.
- Synth (3): the mixer's `level` knob has no control, since none was asked for. No problems list either; editors mark problems in place, so an error in a hidden tab is easy to miss.
- Classroom (4): I added pause/resume beside the time slider, because otherwise a person who drags it cannot resume.
- Player (5): no pause button.
- "Reset" restores text only, not time or knobs.
- Editing in the past drops the later record.
- Shared knobs take the first knob's value at opening.
- `restartButton` keeps current texts and knob settings.

## 4. What the core must offer
Not listed in the brief:
- **Wiring:** connect an output to an input; merge event streams in a fixed order; a defined step order; defaults for unwired value inputs.
- **Package declarations:** the kind (value/event) of each input and output; each knob's default as well as range; the data shape of each event input (rule 20); view names usable as titles.
- **Loading without running:** the checker needs a package's declarations before the page is built.
- **Text:** what the text was at the moment the run is at; keeping the last good version running while the current one has problems.
- **Time:** the earliest and latest recorded moments; the size of one step; moving forward within the record (the brief lists only "earlier"); dropping the later record on a new input; knowing that "start over" keeps texts and knobs.
- **Several knobs at once:** setting them in the same step, and at time zero.
- **Broken:** whether stepping back clears it; a message saying what broke; whether a program whose first text has problems counts as broken (the player needs it to, or it would be silently dead).
- **Log and problems:** each tagged with its program.
- **Views:** a view must follow moves in time, and the same program's view may need to be mounted again when a tab reopens. Sound must stop on pause and not burst on replay.
- **Browser:** a way to hold the clock until the first click, where audio requires it.

## 5. What it cannot say
- Anything conditional or computed: "pause when `mix` goes over 0.9", "show this panel only while there are problems", "area times two".
- Anything that changes the set of programs or wires while running: "add a voice", "solo A", "swap which voice the keys play".
- Value output driving a knob.
- Proportions, sizes (except a large knob), colours, free text such as instructions, or a layout that differs by screen.
- Saving, sharing, loading or choosing among example texts.
- Charts of a value over time, unless a package provides the view.
- Keyboard shortcuts or playing notes from the computer keyboard.
- A custom control, such as an XY pad driving two knobs.

For client 6 specifically: "a button that switches what you hear between A and B, and highlights whichever is louder" cannot be said.

## 6. The hardest part
Deciding how much happens without being written. Short descriptions are only possible if replay, editing in the past, bad text, broken runs, stretching and tab titles all have fixed answers. Each answer is a guess about the core that the writer cannot override, and a wrong one cannot be worked around from inside the language. The `broken` screen and the player show this: with no text shown, a bad program file must somehow count as broken, or the page just sits silent. The smaller trap was in the notation itself: packages and programs want the same names.

I have not run or parsed any example against a reader or package, since neither exists.

## 7. Difficulty
2 out of 5.
