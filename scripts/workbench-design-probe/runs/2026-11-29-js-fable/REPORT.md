# Report

## 1. The design in ten lines

1. A client is one ES module that imports plain functions from `'workbench'` and default-exports `page(…)`.
2. The reader runs the file once; what the calls return is inert data, which a checker reads against the packages' declarations.
3. Declarations are top-level statements: `program(name, {package, text|file, locked, knobs})`, `wire(output, input)`, `link(name, knob, …)`. Calling one adds it to the page.
4. A program's things are named by four methods: `.input('n')`, `.output('n')`, `.knob('n')`, `.view('n')`.
5. What the person sees is a tree of parts: `editor`, `view`, `knob`, `readout`, `problems`, `log`, `transport`, `timeline`, `button`, `text`, inside `row`, `column`, `tabs`, `when`.
6. Layout has one rule (small parts take their size, big parts share the rest equally) and one adjuster, `.share(n)`.
7. Behaviour is data too: nine actions (`pause`, `send`, `set`, `resetText`…) go on buttons and keys; five conditions (`isBroken`, `hasProblems`…) go in `when`.
8. No function is ever held in the description, so there are no callbacks; JavaScript is used only to build it.
9. One page is one run on one clock; pause, step back and start over are always for every program at once.
10. Everything left out has a stated default (run starts running, problems means all programs, a broken run gets a standard strip), and every mistake has a numbered message.

## 2. Decisions

| Decision | Passed over | Why |
|---|---|---|
| Programs and things are JavaScript values (`lead.knob('cutoff')`) | Paths in strings (`'lead.cutoff'`) | A path string is a second small language, which the brief rules out; and a mistyped variable fails at once, on its own line. |
| Thing names stay strings inside a method call | Properties (`lead.knobs.cutoff`) | A wrong property is silently `undefined`; a wrong string reaches the checker, which can answer with the package's real names (E20). |
| `program`, `wire`, `link` add themselves to the page when called | One big `client({programs, wires, page})` object | The programs must be made before the layout anyway, to be referred to. A second list of them is one more thing to forget and keep in step. The cost is hidden state inside the library. |
| The program's name is the first argument, the package a named option | `program('lead', 'voice', …)` | Two strings in a row get swapped. |
| A thing is never a part: `view(p.view('graph'))` | Letting `p.view('graph')` sit in the layout directly | One rule with no exception: "parts come from part functions". The doubled word is ugly; the checker turns the slip into a fix (E50). |
| Flat list of top-level functions | Namespaces (`run.pause()`, `is.broken()`) | One import line, one table to look up; nothing to remember about which object owns what. |
| Children are arguments (`row(a, b)`); options are a last `{…}` on leaf parts only | Arrays of children plus options on containers | Reads like the page. It leaves containers with no options slot, hence the single method `.share(n)`. |
| Layout is rows, columns, big/small, and share | Grids, pixel sizes, CSS, named areas | The five clients need none of them, and a small model gets nested rows and columns right. Styling is the reader's. |
| `editor(a, b, c)` is the switching editor | Only `tabs({a: editor(a), …})` | It is the commonest IDE shape and names its tabs itself. It does overlap `tabs`; the page says which to use when. |
| Read-only is a fact about the program (`locked`) | An option on `editor` | Said once; it also lets the checker refuse `resetText` on it (E63). |
| `link` for one knob driving several | A page-level knob with its own range and a mapping to each target | Mapping needs arithmetic. Same range or error (E41) covers the brief's cases. |
| Behaviour as action values; no functions anywhere | `onClick: () => core.pause()` | Functions would make the description a program: unreadable to a checker, and a small model's surest way to write something wrong. Also what keeps the file safe to run once and throw away. |
| `when(condition, part, otherwise)` with a closed set of conditions | A `broken:` option on `page`; or comparisons on outputs | `when` covers the player's broken line and more (problems only when there are some) with one construct. Comparisons on outputs start an expression language; I stopped before it. |
| Using `isBroken()` anywhere switches off the standard broken strip | An explicit `brokenStrip: false` | The writer who handles the broken state has said what they want; a second switch could only disagree with it. This is the one implicit rule I am least sure of. |
| One run per page | Runs per program or per group | The brief says the core runs all the programs together. It makes "one time slider moves both" true with no construct at all. |
| The run starts running unless told otherwise | Starting paused | "Sees the result live". Example 5 still writes `start: 'running'`, because the brief asks for it by name. |
| Only `import … from 'workbench'` (E02) | Sharing set-up between clients by importing (5 from 3) | One file is the whole client; a reader never has to open a second. Costs fourteen repeated lines in example 5. |
| Ordinary JavaScript allowed for building (helpers, `map`) | A fixed subset checked without running | Forbidding `const row3 = …` or a helper would need its own rules and messages. Since no function survives into the description, running the file once is harmless. Examples 1 to 5 use none; 6 uses one helper. |
| Starting text is `text` (a string) or `file` | Text only | Five program texts inside one client file drown the client. |

## 3. What I guessed

- Packages are found by name; the reader is given them. The client does not say where they live.
- The program texts in the examples (`y = sin(x)`) are made up. The language treats text as opaque.
- Program text files (`lead.voice`) sit beside the client and the reader loads them.
- "Step back" means a number of clock steps; a "moment" is a step number.
- The run can also move *forward* again to a recorded moment, and can step forward one step while paused.
- Moving back out of a broken run makes it not broken (example 6 relies on this).
- Starting paused is possible. The usual client starts running.
- Changing a knob, sending an event and replacing a text are all recorded inputs, so moving back undoes them in the run. What the editor shows after moving back is left to the reader.
- When a text has problems, the core goes on with something sensible (the last good text, or that program stands still). The language says nothing about it.
- A wire delivers within the same step, so wire loops are refused (E33). If the core delays by a step, the rule can go.
- Event payloads are JSON values. Outputs have no declared types; a readout shows whatever the latest value is, numbers to `digits` places.
- A view element can be on the page once (E53).
- Example 3 puts no problems list on the page (the brief asks for none); the editor marks problems in place. The mixer's `level` is not shown in 3 because the brief does not place it.
- Knobs are numbers on a continuous range.
- Visual style (colours, type, spacing, the look of a knob) belongs to the reader, not the client.
- The checker can know the line of each call (the library notes where it was called from).

## 4. What the core must offer

Beyond the brief's list:

1. **Wiring.** Connect one program's output to another's input for the run, value to value and event to event, with many events merging in a stated order.
2. **Package declarations without a run.** Names and kinds of inputs, outputs, knobs (with range) and views, readable before any program starts, so the checker can work.
3. **Knob defaults**, and the **default of a value input** that nothing feeds.
4. **Starting conditions.** Start a run with given knob values, and either running or paused.
5. **Change notice.** A way to be told when problems, knob values, outputs, log, time or state change (or one tick per step), not only to ask.
6. **Time in both directions.** The extent of the recorded run; move to any recorded moment, later ones too; step forward by `n` while paused.
7. **Setting several knobs in one step**, so linked knobs never differ.
8. **Problems per program**, each with a start and end position in the text.
9. **Log entries** that carry the program and the moment; and, when broken, the line that says why.
10. **Views bound to one program in the run**, that follow the run when it moves in time, can be hidden and shown again (`tabs`, `when`), and fit the box they are given.
11. **Text replacement at any time**, running or paused, by person or by action.
12. From packages, optionally: a display form for knob and output values (unit, step), which `knob` and `readout` would use.

## 5. What it cannot say

- **Anything computed from outputs**: "You win" at a score, a readout of a sum, a knob that follows an output, a button enabled only above a value.
- **Reacting to an event output on the page** (flash on `bump`). Events can only be wired to programs.
- **Driving a value input by hand.** Value inputs are fed by wires only; there is no slider onto an input.
- **A part that no package and no built-in provides**: a custom chart, an image, a link, rich text.
- **Linked knobs with different ranges**, or any mapping between knobs.
- **Two runs on one page**: one program paused while another goes on, or the same program at two moments side by side.
- **Programs that come and go**: "add a voice" at run time. The set of programs and wires is fixed by the file.
- **Exact layout**: pixel sizes, overlap, floating panels, panes the person can drag, different layouts for narrow screens.
- **State of the page itself** beyond tabs: a mode switch, a wizard, a remembered choice. `when` tests only the run and the texts.
- **Sharing between clients**: a set-up common to two files must be written twice.
- **Saving and loading** texts or runs.

## 6. The hardest part

Saying behaviour without functions, and knowing where to stop. A page needs a few things that feel like code: what a button does, what shows when the run breaks, one knob driving three. Each was easy alone as a data value (`resetText(student)`, `when(isBroken(), …)`, `link(…)`). The hard part was that each one points at a next step: a condition on problems invites a condition on an output, which invites comparison, then arithmetic, and then the description is a program held in call trees, worse than the JavaScript it replaced. I drew the line at "the page may test the run's state and the texts, and may not look at values", and example 6 was written to find out whether a real client fits under it. It does, but the brief's own example of what fails ("You win") is something a person would ask for in the first week.

The second hard thing was layout sizing: making `column(editor, problems, transport)` come out right with nothing written, yet still letting a grid sit "across the bottom". The big/small rule plus `.share` is the least I could find; it is the part of the reference page I would test first on a small model.

## 7. Difficulty

4
