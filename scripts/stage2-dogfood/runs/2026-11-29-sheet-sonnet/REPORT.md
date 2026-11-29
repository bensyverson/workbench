# Report: the `sheet` language

Nothing was run. Everything below was checked by reading only.

## 1. Difficulty

**2**: the draft's `program()`, `handle()` and recursive shapes fit the task directly, and the only real uncertainty is reading another language's record.

## 2. Programs and handles

- **Faces are held Programs:** `face: { kind: "decl", args: [program("face")], required: true }`, written `.face(serif)`.
- **A text box's face** is `ref("face")` inside the shape, so it is written with the Program's value (`face: serif`), as the draft requires.
- **A view** is a handle: `show: handle("view", { of: "face" })`, written `show: serif.view.specimen`. The kit then refuses a missing view with a did-you-mean, and I write no check for it.
- **No fallback to text.** The only strings are printed text.
- **One cost:** a face must be held in a `const`, because the box names it by value. `.face(face("serif")…)` written in place would leave nothing for a box to name.
- **Another:** the face's opening name must be a JavaScript identifier (`face("serif")`), with the real typeface name in `.family(…)`.

## 3. Structure and spelling

A nested value, written as a **literal**, with one recursive shape `box` and no `call`. Faces are named things the boxes refer to.

I first sketched calls with a shape per kind (`across(…)`, `down(…)`, a text box, a specimen box) and dropped it before writing a file:

- A box with both text and boxes would match no `oneOf` branch, so the refusal would be the kit's generic B004. With one shape and optional keys, my check says what to write.
- A single `box` call cannot take both `across` and `down`, since `call` allows one `...key`, last.
- `box(180, 40, …)` leaves width and height easy to swap. `{ width: 180, height: 40 }` does not.

The price is that the shape allows combinations that only my check refuses.

Other choices:

- Every box has `width` and `height` in mm, including the sheet.
- `margin` is one number for all four sides, outside the box (so not counted in `width` or `height`).
- A box with none of `text`, `show`, `across` or `down` is allowed, as blank space.

## 4. Where the draft or the pages made me guess

1. **The face Dialect's name.** The draft says an entry is `{ dialect: "<its Dialect's name>" }`. `task.md` gives the builder and import (`face`) but not the Dialect's name. I guessed `"face"`. If it is wrong, every face is refused with E008.
2. **The face record's keys.** The draft says "`record` is the Program's built record". Nothing says what `.sizes(<smallest>, <largest>)` is recorded as. I guessed `record.sizes = [smallest, largest]`, which assumes a `once` slot with no `as`. record.md shows it could also be `[[7, 18]]` or sit under another key. If the key differs, E006 fires on every text box. If it is a nested list, the comparison silently passes everything.
3. **A path into an argument.** codes.md: "**`arg`**: an argument's position, or a path into it." No page gives the path's format. I pass no `arg` and put the place (`page.down[0].across[1]`) in the message, so my errors land on the `.page(…)` call, not on the box.
4. **`at` for a `program()` slot.** codes.md: "`{ slot: "<slot>", name: "<declared name>" }` places the error at the call of that slot whose `name()` argument is that name". I assumed `program()` counts, since the draft says it declares the name "as `name("<ns>")` would".
5. **A face never given to `.face()`.** The draft says "Every other Program the code opens must be handed to a `program()` argument… is B016", and gives B004 only for text. It does not say what `face: mono` reports when `mono` was never held: B016, B003 or both.
6. **`call.args` for `program()`.** "The Program's own entry is `{ dialect }`: the value under its name… else the first item of the list" describes the record, not `call.args` in a slot's check. I avoided it by checking the dialect in the root check over `record.face`.
7. **A slot and a root construct called `face` and `sheet`**, and a namespace `face` matching the import's name. Nothing forbids these. D031 names only `out`, `in` and `frame`, though the draft also adds `.param` and `.view` handles to builders.
8. **A shape name used inside `data()` in its own definition.** I wrote `listOf("box")` as the draft shows, and bounded leaves as `data("number", { above: 0 })` inside the shape.

## 5. What a check of mine needed from a held Program

| Needed | For | Could it read it? |
|---|---|---|
| `ctx.programs[part].dialect` | refusing a non-face Program in `.face()` (E008; the root check reads the same from `record.face`) | Yes, by the draft. The expected name is a guess (4.1). |
| `ctx.programs[part].record.sizes` | text outside the declared sizes (E006, E007) | **Only by guessing.** The draft hands over the record, but the other language's pages do not publish its layout (4.2). |
| the face's views | a missing view | Not needed: `handle("view")` does it. |

The finding: a language that wants others to check against its declarations has to publish its record's layout, or the draft needs a published form for declarations, as it has for ports and views.

## 6. What I wanted to write and could not

- **"This `ref` or handle's Program must be of Dialect `face`" in the Grammar.** The draft says to refuse the wrong kind in a check. Something like `program("face", { dialect: "face" })` would remove E008 and the dialect guard in `checkSize`.
- **An error placed on a nested box from my own check**, given a documented path format for `arg`.
- **Exactly one of `text`, `show`, `across` or `down` as a shape, with my own message** when it is broken.
- **Not attempted:** checking that boxes and margins fit inside their parent, or that text fits its box. The task does not ask for the first, and the second needs glyph metrics, which are the face's output and not its record. All three examples were added up by hand.
- **No picture.** The data-only Dialect has no output or view; the task asked only for the language and its Programs.

## 7. Mistakes refused

| Mistake | How |
|---|---|
| Text set in a face the sheet does not hold | **The draft's rules.** A face named as text is B004, with the fix. A face Program opened but never given to `.face()` is B016 (or B003, see 4.5). I cannot say whether that message tells the person to add `.face(…)`. A text box with no face at all is my E004. |
| A view the face does not have | **The draft's rules:** B003 with a did-you-mean and the members the face has. |
| Text at a size outside the face's sizes | **My check**, E007. It names the range and what to write. It depends on guess 4.2. |
| A box with both text and boxes | **My check**, E001. |
| A box of boxes holding nothing | **My check**, E003 (`across: []` or `down: []`). |
| A margin below zero | **The kit:** `data("number", { min: 0 })` gives B004. The wording is the kit's, not mine. |

Also refused:

- No face, or no page: B005.
- Two of `show`, `text`, `across` and `down` (other than text with boxes): E002.
- Text without `face` or `points`: E004.
- `face` or `points` without text: E005.
- A face with no sizes: E006.
- A Program that is not a face: E008.
