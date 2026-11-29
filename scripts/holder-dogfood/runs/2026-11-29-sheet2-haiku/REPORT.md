# REPORT: the `sheet` language

Files: `sheet.dialect.js`, `sheet.grammar.js`, `sheet.runtime.js` (named `sheet.` rather than `lang.`), `examples/1.js`, `examples/2.js`, `examples/3.js`, `face.additions.js`. Nothing was run; everything below is checked by reading.

## 1. Difficulty

4 of 5. The boxes, margins, face holding and weight check are routine, but breaking lines by width cannot be done honestly from the measures the face offers (no advance widths), the task gives no sheet size, and the `face` Grammar is not on my pages, so its record shape is a guess.

## 2. What my language sends and takes

- **Takes `measures`** (`ports.in`, a value input, `each: "faces"`, `required: true`). Fixed: the member names are the faces the sheet holds, and the seam is fixed in the Dialect. Tried first: a `to` output from the sheet into each face. Dropped, because a face has no inputs to receive it; the data flows face → sheet only. Tried next: a `declared` input, which a face cannot give because measures are computed as it runs. Settled on the `each` value input, which the draft describes for exactly this case ("an input family: the value … per member", `inputs.<port2>.<name1>`).
- **Sends nothing through a port.** Tried first: a value output `lines` with a list max and a struct per line. Dropped, because nothing I may write reads it (the page's view is out of scope) and it needs an extra max. The lines live in the run's `state` and reach a person through `text(state)`.
- **Holds faces**: `program("faces", { dialect: "face" })`, a non-`once` slot. Fixed. Each face is handed in with `.face(...)`.
- **Reads, at check time, a face's `weights`** through `ctx.programs[name].out.weights.value`. This is a check read, not a port; the face gets its `weights` output from `face.additions.js`.
- **Runtime**: `clock: (record) => ({ demand: true })`, so it steps only when a measure arrives. Its `init` gives `lines: []`. Its `step` reads `record.page` and `record.paper.width` and `inputs.measures[face]`.

## 3. Deliveries

- `examples/1.js`: `.face(text)`. The sheet holds the face Program by its value; a name in text is B004 per the draft.
- `examples/1.js`: `{ text: "...", face: text, … }`. A box names its face by value, not by name: the draft says a Program is "always named by its value", and `ref("faces")` in a shape takes the value and records the name.
- `examples/2.js`: `.part(headline).part(body).part(page)`. The desk holds all three. The draft requires every Program a member names to be a part, so the two faces are parts as well as the sheet's faces. Each Program is built once even though it is held twice.
- `examples/2.js`: `.wire(headline.out.measures, page.in.measures.Display)`, and one such line per face. Written as a line per face, not `.wireEach`, because `.wireEach` takes a `to` family only, and `measures` is an `each` family. Member names are the faces' opening names, since the draft says a member's name is the declared name.
- `examples/3.js`: the same three kinds of line, with a third face and a third `.wire`. Boxes are nested down (1) → across (2) → down (3) → text.
- `face.additions.js`: the `weights` output is delivered to the sheet's check, not wired. `declared` is the draft's way for a language to say what another's check may read.

## 4. Facts about another Program

- **Weights of a face** (for the check): read in the sheet's root `check` from `ctx.programs[name].out.weights.value`. Read where the root's check sees all Programs (draft: "a check that compares across Programs goes in the root's check"). Could: yes, once the face publishes `weights`; otherwise the read is refused at the name.
- **Face's name** (the member name and the box's `face` value): read from the record, where a Program is recorded by name. Could: yes.
- **Face's dialect**: checked by the kit through `program("faces", { dialect: "face" })`. I read nothing about it myself.
- **Face's measures shape**: my runtime assumes `{ unitsPerEm, ascent, descent, xHeight }` as numbers, from the task. Could not check the seam: the face's own seam for `measures` is not on my pages. I wrote the same seam text in the sheet's input, so the wire matches only if the face author uses the same text.

## 5. Where the draft or the pages made me guess

- `ports` placement. The Seams section gives `frames`, `edges`, `ports` and `inputs` with no call named. I put `ports` in `defineDialect`, because `inputs: { object, name }` refers to `globals` and `objects`, which are Dialect keys. Quote: "`ports: { out: {…}, in: {…} }`" under "Seams: ports, frames and inputs".
- Whether a face's `measures` seam is a record of four `f64`. Quote: "Output `measures`, a value of `{ unitsPerEm, ascent, descent, xHeight }` (numbers)".
- `ctx.programs[name]` with a bracket, since the name is data in a record. Quote: "`ctx.programs.<part>` is `{ name, dialect, out, in, frame, param, view }`". I assumed `<part>` is the Program's opening name.
- Record of a non-`once` decl with no calls. Quote (record.md): "Any other decl slot becomes a list of its calls' arguments". Not said whether the key is absent or `[]`, so the face's `declared` reads `record.cut ?? []`.
- A face's `cut` record. The face Grammar is not on my pages, so I assumed `record.cut` is a list of `{ weight, slant }`.
- `step` order. Quote: "`ctx.inputs` holds each value input converted…". Not said whether `step` runs before every required member has a value, so the runtime reads `inputs.measures[face].ascent` without a guard.
- Whether a `required` `each` member with no wire is refused when a Program is built alone. Quote: "A `to` member that no wire … carries" (warning) and "a required member no wire feeds" (S code, under a workbench). Not said for a Program that is not in a workbench, so file 1 may or may not be refused.
- Desk's calls. Only the draft's `.part`, `.wire`, `.wireEach` are on my pages; I used `.part` and `.wire` and omitted `.clock`, `.show`. I did not write `.clock("none")`, because a face may tick.
- Choices that are mine, not the pages': the sheet's `paper` slot (`width` in mm, because the task gives no sheet size); the state's `lines` max of 500; the code letter `T`; the weight shape `min: 100, max: 900, whole: true`; `weights` seam `list<f64, 801>`.

## 6. What I wanted to write and could not

- **Line breaking by width.** The measures are `unitsPerEm, ascent, descent, xHeight`. There are no advance widths, so the width of a line cannot come from the face. I wrote `ADVANCE_EM = 0.5` as a placeholder. Line widths therefore do not depend on the face, and only leading does. The smallest change that would let me say it: a value per face giving the advance of each character (for example a `advance(<char>)` lookup, or a width table).
- **A sheet's size.** The task says nothing. I added a `paper` slot. The smallest change for the kit: none needed; this is a decision the task should settle.
- **Wiring all of a `to`-less `each` family in one line.** `.wireEach` is refused for an `each` family, so each face gets its own `.wire`. Acceptable, but a person must remember one line per face.
- **Checking the seam match on paper.** I cannot tell whether the sheet's and the face's `measures` seams are the same text until a desk is built.

## 7. Who is in control

- **The desk decides which faces feed the sheet**: by which `.wire` lines it writes. A face the sheet holds but the desk does not wire is refused (a required member no wire feeds), at the desk's build.
- **The face's runtime decides the measures**: every change to a face changes the lines, with no line of mine naming it.
- **The kit decides when `step` runs** (demand clock). I cannot see the order.
- **The 500-line cap** is a number I chose in the Dialect's `state`. A page longer than that is a run error (N002) when a person runs it, not a refusal of the file.
- **`AVERAGE_ADVANCE_EM = 0.5`** in `sheet.runtime.js`: anyone who edits that one line changes every line break in every sheet.
- **The weight check** runs against the face's `weights` at build. Removing a cut from a face makes every box that uses that weight refused the next time the desk builds.
- **Nesting**: unbounded by my shapes; the kit refuses past 64 levels of a named shape (draft: "The kit refuses any value past 64 levels of named shapes").
- **Things an author cannot change by editing one line**: the margin floor (in the shape, `min: 0`, so negative margins are refused everywhere); the weight range (in the shape); the list max of lines (in the Dialect state, not in a Program).

## 8. Mistakes refused

- **Text set in a face the sheet does not name**: refused by the kit, B003. `ref("faces")` in `textBox` resolves only to faces the sheet holds, with a did-you-mean. I cannot verify on paper that the B003 text says what to write (`.face(...)`); the draft gives only "B003, with a did-you-mean".
- **A weight the face does not have**: refused by my check, T001, at the box's call (`at: node.at`), with a tip listing the weights the face has. Depends on the face publishing `weights` (`face.additions.js`).
- **A Program handed over that is not of the `face` language**: refused by the kit: `program("faces", { dialect: "face" })`, "takes only a Program of that Dialect; any other is B004" (draft).
- **A box that holds both text and boxes**: refused by the kit, B004: `box` is `oneOf("textBox", "acrossBox", "downBox")`, and an object shape takes only its own keys, so `{ text, across }` fits no branch. Its message names the key and the keys the shape takes; it does not say "a box holds text or boxes, not both". That wording is the kit's, not mine.
- **A margin below zero**: refused by the kit, B004: `data("number", { min: 0 })` in each box shape.
- **A face whose measurements never reach the sheet** (files 2 and 3): refused by the kit, as an S code for a required member no wire feeds, at the desk's build. Not refused in file 1, which has no desk (see §5).
- **Size of text at zero or below**: not in the task's list; refused by `above: 0`.
