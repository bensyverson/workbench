# Workbench client language: reference

A client is **one JavaScript file**, an ES module. It imports functions from `'workbench'`, calls them to
describe a page, and exports the page as its default export. The reader runs the file **once**, takes the
description, checks it, and builds the working page over the core.

```js
import { program, page, row, column, editor, view, knob, problems, transport } from 'workbench'

const curve = program('curve', { package: 'plot', text: 'y = sin(x)\n' })

export default page(
  row(
    column(editor(curve).share(3), problems(), transport()),
    column(view(curve.view('graph')), knob(curve.knob('zoom'))),
  ),
)
```

## The five ideas

1. **Declarations** are statements at the top of the file: `program`, `wire`, `link`. Calling one adds it to
   the page. There is no list to keep in step.
2. **Things** belong to a program and are named by a method on it: `p.input('n')`, `p.output('n')`,
   `p.knob('n')`, `p.view('n')`. The names are the ones the package declares.
3. **Parts** are what the person sees. Every part is made by a part function (`editor`, `view`, `knob`, `row`…).
   A thing is never a part by itself: write `view(p.view('graph'))`, not `p.view('graph')`.
4. **Actions** (`pause()`, `send(…)`, `resetText(p)`…) say what a button or key does.
   **Conditions** (`isBroken()`, `hasProblems(p)`…) say when a part is shown. Both are values, made by calls.
5. **Nothing in the description is a function.** There are no callbacks and no handlers. Ordinary JavaScript
   (`const`, helper functions, `map`) may be used to *build* the description, because the file is run only once.

One page has **one run**: all its programs step together on one clock. Pausing, moving back and starting
over always apply to all of them.

## Declarations

### `program(name, options)` → a program
Adds a program to the page and to the run.

| option | meaning | when left out |
|---|---|---|
| `package` | name of the package (the language) | required |
| `text` | the starting text, a string | exactly one of `text`, `file` is required |
| `file` | path of a file holding the starting text, relative to the client file | 〃 |
| `locked` | `true`: the person cannot change the text; editors show it read-only | `false` |
| `knobs` | starting knob values, e.g. `{ level: 0.8 }` | each knob starts at its package default |

`name` is unique on the page, starts with a letter, and holds letters, digits, `_` and `-`. It is what tabs,
labels, problems and the log call the program. The program text is the package's business; this language
never looks inside it.

### `wire(output, input)`
Feeds one program's output to another's input, for the whole run. Value goes to value, event to event.
One output may feed many inputs. An event input may have many wires (events merge, in the order of the
`wire` calls). A value input may have one. Wires may not form a loop.
An input with no wire: a value input reads its package default; an event input gets only what `send` sends.

### `link(name, knob, knob, …)` → a link
One page knob that drives two or more program knobs, which then always hold the same value.
The knobs must have the same range. The link starts at the first knob's starting value.
A link is used wherever a knob is: `knob(depth)`, `set(depth, 0.5)`. Its linked knobs are then no longer
used singly.

## Things

| call | is |
|---|---|
| `p.input('name')` | an input of program `p` |
| `p.output('name')` | an output |
| `p.knob('name')` | a knob |
| `p.view('name')` | a view |

## Parts

Leaf parts. Options are always a last `{…}` argument and may always be left out.

| part | shows | options (default) |
|---|---|---|
| `editor(p, …)` | The text of `p`, editable unless `p` is locked, with its problems marked in place. Given several programs: one editor with a tab for each, named by program. | `marks` (`true`) |
| `view(p.view('n'))` | The package's view, as is. A view may be placed once on a page. | none |
| `knob(k)` | A control for a program knob or a link, over its range. | `label` (see Labels), `size`: `'small'`, `'normal'`, `'large'` (`'normal'`) |
| `readout(p.output('n'))` | The output's latest value. | `label` (see Labels), `digits` (`3`) |
| `problems(p, …)` | The problems of the programs given, with positions. Choosing one moves that program's editor to it. | no programs given: all programs |
| `log()` | The core's log. | none |
| `transport()` | Start over, step back, pause/resume, step forward, and where the run is in time. | `step`: steps per press (`1`) |
| `timeline()` | A slider over the recorded run. Dragging pauses the run and moves it, back or forward. | none |
| `button(label, action)` | A button. `action` is one action or an array of actions, done in order. | none |
| `text(string)` | The words, as a line of text. | `size` (`'normal'`) |

Parts that hold parts:

| part | meaning |
|---|---|
| `row(part, …)` | parts side by side, left to right |
| `column(part, …)` | parts stacked, top to bottom |
| `tabs({ Label: part, … })` | parts sharing one place, one shown at a time, the first one first; the person switches |
| `when(condition, part, otherwise)` | `part` while the condition holds, else `otherwise`; `otherwise` left out: nothing |

**Labels.** A knob's or readout's label, when left out, is the thing's name (`zoom`); on a page with more
than one program it is the program's name and the thing's name (`lead cutoff`). A link's is the link's name.

**Size.** Every part is *big* or *small*. Big: `editor`, `view`, `problems`, `log`, `tabs`, and any `row`,
`column` or `when` that holds a big part. Small: the rest. In a row or column, small parts take their
natural size and big parts divide what is left **equally**. `anyPart.share(n)` changes one part's portion
(default `1`; on a small part it makes it take a portion too). In a row, `timeline` and `text` widen to
fill spare width. `.share` is the only method a part has. Nothing is resizable by the person.

## The page

### `export default page(part, options)`
The file's default export. The part fills the browser window.

| option | meaning | when left out |
|---|---|---|
| `title` | the page title | the client file's name |
| `start` | `'running'` or `'paused'`: the run's state when the page opens | `'running'` |
| `shortcuts` | `{ key: action, … }`; keys are named as in `KeyboardEvent.key` (`'ArrowLeft'`, `' '`, `'r'`). Not active while the person types in an editor. | none |

**When the run breaks.** If `isBroken()` appears nowhere in the file, the reader lays a strip over the top
of the page with the log's last line and a start-over button. If the file uses `isBroken()`, the reader
adds nothing: the page has said what to show.

## Actions

| action | does |
|---|---|
| `pause()` `resume()` `pauseOrResume()` | pause the run; resume it; whichever applies |
| `restart()` | start the run over from its first moment |
| `stepBack(n)` `stepForward(n)` | pause, and move `n` steps (default `1`) back or forward |
| `set(knob, value)` | set a program knob or a link |
| `send(input, value)` | send one event to an event input; `value` is any JSON value, default `null` |
| `resetText(p)` | put `p`'s text back to its starting text |
| `setText(p, string)` | replace `p`'s text |

Actions are used in `button(label, action)` and in `shortcuts`. Nowhere else.

## Conditions

| condition | holds while |
|---|---|
| `isRunning()` `isPaused()` `isBroken()` | the run is in that state |
| `hasProblems(p, …)` | any program given (none given: any program) has a problem in its text |
| `not(condition)` | the condition does not hold |

Conditions are used as the first argument of `when`. Nowhere else.

## What the checker enforces

The checker runs the file, then checks the description against the packages' declarations. Each message
names the file and the line of the call at fault: `examples/3.js:14: E21: …`. Errors (E) stop the page from
being built; warnings (W) do not.

**The file**
- E01 `the file's default export must be page(…)`
- E02 `a client may import only from 'workbench'; found import from '‹x›'`
- E03 `unknown option '‹x›' for ‹call›; its options are: ‹list›`
- E04 `‹call› got a function; a description holds no functions. Use an action such as pause() or send(…)`
- E05 `‹call› argument ‹n› should be ‹kind›; got ‹what it got›`

**Programs**
- E10 `two programs are named '‹name›'; names must differ`
- E11 `'‹name›' is not a usable program name; start with a letter, then letters, digits, _ or -`
- E12 `no package named '‹x›'; the packages are: ‹list›`
- E13 `program '‹name›' needs exactly one of text, file`
- E14 `program '‹name›': cannot read file '‹path›'`
- E15 `program '‹name›': starting value ‹v› for knob '‹k›' is outside its range ‹lo›–‹hi›`

**Things**
- E20 `package '‹pkg›' has no ‹input|output|knob|view› named '‹x›'; its ‹kind›s are: ‹list›`
  (when ‹x› is a thing of another kind: `…; '‹x›' is one of its ‹kind›s, use .‹kind›('‹x›')`)

**Wires**
- E30 `wire takes an output, then an input; got ‹what it got›`
- E31 `cannot wire ‹p.out› (‹value|event›) to ‹q.in› (‹event|value›); both ends must be the same kind`
- E32 `value input ‹q.in› is already wired from ‹p.out›; a value input takes one wire`
- E33 `wires form a loop: ‹a› → ‹b› → … → ‹a›`

**Links**
- E40 `link '‹name›' needs at least two knobs`
- E41 `link '‹name›': ‹p.k› has range ‹lo›–‹hi› but ‹q.k› has ‹lo›–‹hi›; linked knobs must share a range`
- E42 `‹p.k› is already in link '‹other›'; a knob can be in one link`
- E43 `‹p.k› is driven by link '‹name›'; use the link here: ‹knob|set›(‹name›…)`
- E44 `two links are named '‹name›'`

**Parts**
- E50 `‹p.view('graph')› is a ‹view›, not a part; wrap it: ‹view(p.view('graph'))›`
  (likewise `knob(…)` for a knob or link, `readout(…)` for an output, `editor(…)` for a program)
- E51 `‹part›(…) takes ‹a view|a knob or link|an output|programs›; got ‹what it got›`
- E52 `this ‹part› is placed twice; a part value goes in one place. Call ‹part›(…) again for a second one`
- E53 `view ‹p.view› is shown twice; a view can be placed once on a page`
- E54 `share takes a number above 0; got ‹v›`
- E55 `tabs needs at least two labelled parts`
- E56 `when takes a condition first, such as isBroken(); got ‹what it got›`
- E57 `'‹v›' is not a size; sizes are: small, normal, large`
- E58 `‹row|column› is empty`

**Actions and conditions**
- E60 `button '‹label›' needs an action, or an array of actions; got ‹what it got›`
- E61 `send takes an event input; ‹p.in› is a value input, which is fed by wire(…)`
- E62 `set(‹knob›, ‹v›): ‹v› is outside the range ‹lo›–‹hi›`
- E63 `program '‹name›' is locked; resetText and setText cannot change it`
- E64 `'‹key›' is not a key name; examples: 'ArrowLeft', ' ', 'Enter', 'r'`
- E65 `an action is used as a part; put it in button(label, action) or in shortcuts`
- E66 `the page starts paused and has nothing that resumes it; add transport(), or an action resume()`

**Warnings**
- W01 `program '‹name›' is not shown by any part and has no wire; it runs unseen`
- W02 `value input ‹p.in› has no wire; it will read its default, ‹v›`
- W03 `the same wire is declared twice: ‹p.out› → ‹q.in›`
- W04 `link '‹name›' is not used by any knob(…) or set(…); its knobs stay at ‹v›`
