# Report

## 1. The design in ten lines

1. A file is one fixed import line and one `export default client("Title")...` chain.
2. `.program(name, package, file?)` declares what runs.
3. `.wire("a.out", "b.in")` connects programs.
4. `.autoplay()` and `.whenBroken(line)` set the two page-wide behaviours.
5. `.page(...)` holds the pieces, stacked.
6. Arrange with `ui.row`, `ui.column`, `ui.tabs`.
7. Show with `ui.editor`, `ui.view`, `ui.value`, `ui.problems`, `ui.log`.
8. Control with `ui.knob`, `ui.transport`, `ui.timeline`, `ui.send`, `ui.resetText`.
9. Adjust with `.title`, `.share`, `.large`, `.readOnly`.
10. Panels stretch, controls stay small; nothing appears that was not written.

## 2. Decisions

| Decision | Passed over | Why |
|---|---|---|
| One fixed import, `{ client, ui }` | Importing each piece by name; globals | A small model forgets to import a name it uses. This line never changes. Globals would hide where the names come from. |
| Layout is a tree of rows and columns | Named regions (`left`, `bottom`); a grid with coordinates | Nesting covers all six clients with two words, and the indentation looks like the page. |
| One `ui.tabs` for any pieces | A multi-text editor plus a separate "problems/log switcher" | Examples 2 and 3 ask for the same thing: one place, several occupants. |
| `ui.editor` takes exactly one program | `ui.editor("a","b")` | Follows from the line above; one way to say it. |
| Members are `"program.member"` strings | Two arguments; `ui.of("a").knob("b")` | Short and familiar. It is a name path with one dot, not a language. |
| Shared control is one knob with several targets | A declared "master knob" that wires into knobs | No new kind of thing, and the link is visible where the control is. |
| Wires are client-level | Wiring inside the layout | They hold whether or not anything is shown (example 5). |
| Starting texts are files | Program text in the client | Text in a string would be a second language inside a string. |
| Opens paused unless `.autoplay()` | Running by default | "It starts by itself" is then visible in the file. Rule 26 catches the forgotten case. |
| `transport` is one piece; `timeline` is separate | Separate pause, step and restart buttons | They nearly always go together. A slider takes different room. |
| `.whenBroken(line)` | Conditions such as `ui.when(...)` | One need, one method. Conditions would turn the language into a programming language. |
| Nothing is added implicitly to the page | Automatic problems list, transport or knobs | The player must show no problems, and a reader should see all of the page. Editor underlines are the one built-in extra. |
| Only literals and chains | Allowing `const` helpers for the three voice rows | Repetition is cheap to write and read; a file stays checkable without running it. |
| `.page` takes several pieces as a column | Exactly one root piece | `.page(a, b)` is what a writer would try, and it has one sensible meaning. |
| Relative `.share(n)` only | Pixels or percentages | Relative sizes cannot overflow the window. |

## 3. What I guessed

- A package declares its inputs, outputs, knobs, ranges and views once, independent of the program text, and has a starter text.
- A package's id is the bare name used here (`"plot"`, `"voice"`, `"keys"`, `"mixer"`).
- Value outputs are shown as the package formats them, or as a short number.
- "Step back" means one clock step. "Start over" returns to the first moment and keeps the current texts and knobs.
- Resetting a text does not restart the run.
- Resuming from an earlier moment, or acting there, discards the later history.
- "Broken" means what the core says it means. A text problem that does not break the run does not trigger `.whenBroken`.
- If the run leaves the broken state, the page returns. In the player nothing on screen can cause that, so reloading is the way out.
- "Pause and step back" is satisfied by `ui.transport`, which also offers start over.
- Example 3 asks for no problems list and no mixer level knob, so it has neither. Underlines in the editor still show problems.
- Example 4 does not ask to start running, so it opens paused with a transport.
- Edits are not saved across reloads.
- The synth's output as audible sound is the packages' or the core's business. A browser may require a click before sound, which would affect the player's start.
- The files named in `.program` (`lead.js` and so on) are supplied with the client; I did not write them.
- The note event in example 6 carries a pitch number.

## 4. What the core must offer

Beyond the brief:

- **Wiring**: connect an output of one program to an input of another, deterministically, with fan-out, and a defined default for an unwired value input.
- **Moving forward** to a later moment already reached. The brief lists only moving earlier, and a slider that goes "back and forth" needs both.
- The **time**: the current moment, the latest moment reached, and the length of one step, in a form fit to show.
- **Starting paused**, at the first moment.
- Problems and log entries **tagged with their program**, and a position the editor can jump to.
- **Notification** when any of these facts change, or leave to read them every frame.
- Setting several knobs **within one step**, so a shared knob is never half applied. These sets are recorded like any other.
- **Knob values after start over and after moving in time**, so controls can follow.
- Whether a text replacement is accepted while the run is paused or in the past, and what it does to history.

From a package:

- Its declarations **readable before running**, so the checker can work.
- For each input and output, a **type** (for wire and send checks) and, for event inputs, the shape of the data.
- For each knob, range, step and default.
- A **starter text**.
- A way to **create a view** for a given running program, any number of times, that resizes to its box.
- How to **format** a value for a readout.
- Optionally, **syntax colouring** for the editor.

## 5. What it cannot say

- A page whose content depends on the run: a lesson that reveals step two when `area` passes 10, or a warning shown when a signal clips.
- A client whose number of programs changes, such as "add a voice". (This is the one noted beside example 6.)
- Anything computed: the difference between two areas, a knob mapped to another on a curve, a shared knob across different ranges.
- Driving a value input from the page, or sending events from the keyboard, MIDI or a click inside a view. A view that edits the text (painting tiles) is also out.
- A history chart of a value, since only the latest value is shown.
- Styling: colours, fonts, spacing, fixed pixel sizes, floating or overlapping pieces, draggable dividers.
- Saving, loading, sharing, or several pages.

## 6. The hardest part

Sizing. The six descriptions say where things go ("under", "beside", "across the bottom", "fill the page") and never how big they are. A writer should not have to say it, so the defaults must carry it. "Panels stretch, controls take what they need" plus `.share(n)` is my answer, but it is the part I trust least. A view is a finished element from someone else, and I do not know whether it has a natural size. A column of three face rows, a meter and a knob may come out cramped. The numbers in `.share` are guesses that only a rendered page could confirm.

A smaller trap of the same kind is the shared knob. "One control, several knobs" is easy to write, but it needed a rule for what happens when the values differ at the start (the first wins), and the core has to record that.

## 7. Difficulty

**3** out of 5. The vocabulary falls out of the core's list of facts and actions. The work is in the defaults, which could not be tested without a renderer.
