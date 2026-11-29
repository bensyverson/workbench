# Report

## 1. Difficulty

**2.** The draft's input family, `program()` and `declared` output fit the task almost directly; the thought went into refusal messages and into face measurements that hold no letter widths.

## 2. What my language sends and takes

| Port | Fixed or follows the Program | What |
|---|---|---|
| `in.measures.<face>` | follows: `each: "face"`, one per `.face(…)` | that face's `{ unitsPerEm, ascent, descent, xHeight }`, `required: true` |

- The sheet sends nothing. A picture is not a port, and the task asks for no data out.
- **What I tried first:** the input family, and I stayed with it. The number of faces is unlimited, which rules out fixed ports. A fixed list input would need a maximum and would lose which face is which. A handle argument (`.face(serif.out.measures)`) says nothing about who runs or delivers.
- `required: true`, with no default, so that a forgotten wire is refused instead of the page being set with made-up numbers.
- Names in text: none. A face is named by its value (`face: serif`).
- `face.additions.js` adds one `declared` output, `weights`. `measures` already exists.

## 3. Deliveries

`examples/1.js` has none: it is a sheet alone, and does not run as a real page.

`examples/2.js`:
- `.wire(display.out.measures, page.in.measures.display)`
- `.wire(body.out.measures, page.in.measures.body)`

`examples/3.js`:
- `.wire(display.out.measures, page.in.measures.display)`
- `.wire(body.out.measures, page.in.measures.body)`
- `.wire(mono.out.measures, page.in.measures.mono)`

Each is a plain `.wire` from a face's value output to the sheet's family member. There is no other way here: `.wireEach` takes only a `to` family, and an `each` family's wires are each written. A `to` family would make the sheet the sender, and the data goes the other way. One line per face is also easy to read.

The cost is that each face is named three times in a desk file: `.face(x)`, `.part(x)` and the wire.

## 4. Facts about another Program

| Fact | Needed by | Read from | Could it? |
|---|---|---|---|
| It is a `face` Program | kit | `program("face", { dialect: "face" })` | yes |
| Its name | `ref("face")`, record | the held value | yes |
| The weights it has | root check, T006 | `ctx.programs.<face>.out.weights.value` | only after `face.additions.js` |
| Its measurements | runtime | `inputs.measures.<face>`, wired by the desk | yes, at run time |
| Its letter widths | line breaking | nowhere | **no**: `measures` has none (section 6) |

## 5. Where the draft or the pages made me guess

1. **The face's record.** `face.additions.js` assumes her slot is `cut`, with no `as`, recorded as a list of the `{ weight, slant }` objects ("With `once`, `record.<slot>` is that object; without, a list of one per call"). I have not seen her Grammar. I do not know what an uncalled slot leaves, hence `?? []`.
2. **`list<f64, 801>`** assumes weights are whole numbers (801 values from 100 to 900). If hers can be fractional, the maximum is wrong.
3. **Her `measures` seam** is assumed to be a record of four plain `f64`, with no frame or scalar tag, so that my seam text fits it.
4. **`inputs: { object, name }`.** I left it out. API.md shows it for "value inputs, read as `<name>.<value-in>`", and the draft says "A lambda cannot read a family's input". I have no lambdas. define/README's Draw bullet ("like a value input, it needs the Dialect's `inputs` object") may mean `defineDialect` wants it anyway.
5. **A required input on a Program alone.** "`required: true`, // or `default: <v>`" and "a required member no wire feeds" describe wiring. Nothing says what file 1, with no desk, does. I assume it builds and checks (weights included) and does not run as a page.
6. **The clock.** "its run then steps only when an input arrives" does not say whether a changed value input counts, and `.clock` is not among the draft's workbench calls. I used `{ frame: true }`, which re-sets the page every frame.
7. **Whether face values are there at the first step**, and what `inputs.measures.<name>` is if the face has not stepped yet. I assume a wired value is always present. The runtime does not guard it, nor against `unitsPerEm: 0`.
8. **Sign of `descent`.** Not stated; I take its absolute value.
9. **The check after a B003 or B004.** record.md says "A construct's `check` still runs and sees the bad value". I guard the `ctx.programs` read with the sheet's own `record.face`. I assume a wrong-Dialect Program does not end up there with the check still running; if it did, reading `.out.weights` would add a D diagnostic after the B004.
10. **`ctx.nodes` and `ctx.programs` together.** `ctx.nodes` is in the built pages, `ctx.programs` in the draft. I assume one `ctx` has both.
11. **Imports.** `import { face } from "face"` and `"desk"` follow task.md, although START.md says "Import only from `kit/define` and your own files" (read as being about language files, not Programs).
12. **`face.additions.js`** is a fragment to paste into her `ports.out`, not a module that loads by itself.
13. **`seam` for a record with `each`.** No example shows a record seam on a family; I assume it works as on any input.

## 6. What I wanted to write and could not

- **Real line breaking.** The measurements have no advance widths, neither per letter nor average, and none per weight. The runtime takes each character to be one x-height wide. Lines do follow each face's own numbers, but a narrow face and a wide face with the same x-height break alike, and bold breaks like regular. I did not add a width to her Dialect: task.md names these four numbers as the measurements, and her Program would have to compute something new. With real fonts, this is the first thing to ask her for.
- **A refusal of crossed wires.** `.wire(body.out.measures, page.in.measures.display)` fits by type, so a page can silently be set by the wrong face's numbers. My language cannot see the desk's wires. A smallest change: a way for an input family member to say that it takes only the output of the Program it is named for, or one call that wires each held Program to its member.
- **My own wording for B003, B004 and the unwired input.** I cannot say "add `.face(mono)`" or "write `.wire(mono.out.measures, page.in.measures.mono)`" myself.
- **A picture.** There is no view: the task did not ask for a UI, so the page shows as `text(state)`, a list of placed lines.

## 7. Who is in control

Things that happen and that no line of the three files states:
- The page is set again every frame (my runtime's clock).
- Boxes `across` get equal widths. An author cannot give one column more by editing a line; there is no such key.
- A box's margin is the same on all four sides, and neighbouring margins add rather than collapse. No margin written means 0.
- Line spacing is ascent plus descent. There is no leading to set.
- Character width is the x-height (section 6).
- Breaks happen at spaces only. A word wider than its box sticks out. Newlines are not treated specially.
- Text running past the foot of the paper is kept and flagged in `text(state)`, not refused.
- `slant` is ignored: no box can ask for italic, and `weights` does not say which slants exist.
- A named face that no box uses must still be wired in a desk.

Paper size, faces, text, size, weight, margins and every delivery are each stated and editable in one line. (`paper` is a call I added, required, because lines cannot be broken without a width.)

## 8. Mistakes refused

| Mistake | What refuses it | Does the message say what to write? |
|---|---|---|
| Text in a face the sheet does not name | the draft: `ref("face")` over a `program()` namespace, B003. A string `"serif"` is B004 "with the fix" | B003 gives a did-you-mean; I do not know that it suggests `.face(…)` |
| A weight the face lacks | my check, T006, over the face's `declared` `weights` | yes: the weights it has, or the `.cut` to add |
| A non-`face` Program as a face | the draft: `program("face", { dialect: "face" })`, B004 | the draft does not give the text |
| A box with text and boxes | my check, T001 | yes |
| A margin below zero | the kit: `data("number", { min: 0 })`, B004 | names the place and the bound |
| A face's measurements never reach the sheet (files 2, 3) | the draft: `required: true` on the family, "a required member no wire feeds", an S code per member | the draft does not give the text |

Also refused: T002 (`across` and `down` together), T003 (empty box), T004 (face, size or weight on a box of boxes), T005 (a text box lacking one of them), B005 (no face, paper or box).

None of these has been run, so none is proved.
