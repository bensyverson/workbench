# Report

## 1. The design in ten lines

1. A client is one HTML-like file with a closed set of 15 elements; no CSS, script or expressions.
2. `<program name package file>` declares what runs.
3. `<wire from to>` connects outputs to inputs.
4. `program.member` names any knob, view, input or output.
5. `of` is the one attribute that says what an element is about.
6. Layout is three containers: `rows`, `columns`, `tabs`.
7. Panes (`editor`, `view`, `problems`, `log`) share space; controls take what they need; `grow` overrides.
8. Controls: `knob` (a list drives several together), `readout`, `button`, `transport`, `timeline`.
9. Page-wide behaviour is two attributes: `start` and `broken`.
10. 31 checks, each with a message that says what to write instead.

## 2. Decisions

| decision | passed over | why |
|---|---|---|
| HTML-like tags | JSON, YAML, own indented syntax, JS calls | Layout is a tree; small models write tags reliably; closing tags survive human edits where indentation may not. JSON lacks comments and nests noisily. JS invites arbitrary code. |
| Closed element set, strict checker | allowing HTML/CSS escape hatches | Models will reach for `div` and `style`; an escape hatch makes each page different and unchecked. |
| No text content; `label` only | `<button>Reset</button>` | One way to write words. |
| One `of` attribute | `program=`, `target=`, `source=` | Nothing to remember per element. |
| Starting text in a file | text inline in the element | Programs contain `<`, `&` and significant indentation. Cost: a client is no longer one file. |
| Explicit wires | wiring by matching names; `from=` on programs | Names do not match here (`signal` to `a`), and hidden wiring is hard to review. |
| Shared knob = list in `of` | a separate `<link>` declaration | Read where it is used. Cost: the link exists only through that control. |
| `tabs` for both "problems or log" and "five editors" | an editor with a program switcher | One idea covers both. |
| Whole-run `transport` and `timeline` | per-program time | The core has one clock. |
| `timeline` includes play/pause | a bare slider | Otherwise the classroom page cannot resume after dragging. |
| `broken="line"` replaces the page | an `on-broken` block | The only case asked for is one line. |
| `start` defaults to running | paused | A new page should show a live result. |
| `grow` shares only | pixels, percentages | Cannot overflow; one number. |
| Editor underlines its problems always | only the list | Example 3 asks for no list, yet an author needs to see errors. |

## 3. What I guessed

- Starting texts come from files; edits are lost on reload.
- The synth page (3) has no problems list or log, since none was asked for.
- "Step back" is one clock step. No step-forward button.
- Acting while back in time discards the later record.
- Revert restores text only; it does not restart the run or reset knobs. Restart keeps texts and knobs.
- Rewinding also shows the texts as they were at that moment.
- "Reset" in the classroom is for the student's text alone.
- Shared knobs take the first one's value on load.
- The player (5) shows no pause button, no faces and no cutoff or depth knobs.
- A note event carries a number such as 60 (examples 6).
- File names such as `curve.plot` and `desk.mixer` are placeholders.
- Packages are found by name; how they are installed is outside the language.
- Sound output is the host's or a package's job. A browser may block audio on a page that starts running without a click; the language does not solve that.
- Nothing here has been run: there is no reader or checker, so the examples are checked only by eye and a tag-nesting script.

## 4. What the core must offer

- Connect an output to an input (value or event), including fan-out, merged events, and a one-step delay on loops.
- A package registry by name, and each package's declared members with their kind, readable before running (for checking).
- Knob ranges and starting values; equality of ranges must be testable.
- Event payload types, so `value` can be checked, and a way to parse it.
- The value or event type of each port, if the core wants wires checked more tightly than value against event.
- Problems and log lines tagged with their program.
- The latest moment reached (the slider's far end) as well as the current one; one-step movement; a display form of time.
- A defined rule for acting while back in time.
- Past texts and knob values at the current moment.
- Notice of changes (or cheap polling) so the page can redraw; an error message when broken; whether replaying or live is optional.
- Start in the paused state.
- A decision on what runs while a text has problems.
- From packages: a view that can be created more than once, resizes to the space given, follows rewinding, and says how it is attached to its program.
- From packages: whether a view takes user input (a clickable step grid), and if so that it goes through the core so it is recorded.

## 5. What it cannot say

- Anything conditional or computed: "show a tick when the student's area is within 1% of the teacher's", or disabling a button until there are no problems. This is also why example 6 leaves matching to the ear.
- A number of programs that changes while the page is open ("add another voice").
- A knob driven by another with scaling or offset, or by an output.
- Plotting a readout's history, or any display no package provides.
- Keyboard shortcuts or computer-keyboard playing.
- Visual styling: colours, fonts, exact sizes, a draggable divider.
- Saving, loading or sharing texts.

For client 6's "cannot say" companion: **a lesson that goes through five steps**, each revealing new text and unlocking the next only when the student's output matches a goal. Bench has no state of its own and no conditions.

## 6. The hardest part

Deciding where connection and sharing belong. Wires are facts about the run, so they sit apart from layout. The shared depth knob is half run, half page: I wrote it as one control with several targets, which is the shortest thing to write, but it means the link has no existence without the control. The player shows only the level knob, so its three depths are no longer tied; that is harmless only because nothing there can change them. It also forces an arbitrary rule (the first knob's value wins at load), which alters a program's state just because of how the page is arranged. A top-level `<link>` would be cleaner in principle and one more concept for a small model to get wrong. The runner-up is space: "fill the page", "beside" and "under" must come out right with no CSS, and the pane/control rule plus `grow` is a guess that only a built renderer can confirm.

## 7. Difficulty

2 out of 5. The vocabulary is small and the six clients fall out of it; the real uncertainty is in behaviour the core has not yet defined.
