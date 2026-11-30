# Report: the sheet language, and three plays

## Difficulty

3 of 5. The sheet language itself was direct, but a sheet's check cannot read a face's weights from the held Program, so I had to add a declared output to the face package, and the only seam I could give that output was a string.

## What the languages send and take

- **face → sheet, measurements (run time).** The face's value output `measures`, seam `{ unitsPerEm: f64, ascent: f64, descent: f64, xHeight: f64 }`, declared in `face/face.dialect.js` (already there). The sheet takes it as a value input family `measures`, `each: "face"`, `required: true`, in `sheet/sheet.dialect.js`. What I tried first: nothing, the family was my first choice. Why: `each` gives one input per face the sheet holds, named by the face's Program name, and `required` makes a face with no wire an S113 at composition time.
- **face → sheet, weights (check time).** A new value output `weights` on the face, seam `str`, written `declared: (record) => record.cut.map((c) => String(c.weight)).join(" ")`. What I tried first: reading the weights from `ctx.programs`, which has no record (API.md: "There is no `record`"). Then a list seam, `list<f64, N>`. It needs a max, and a face's cuts have no max, so a bounded list would refuse a face with more cuts. I settled on a string of space-separated weights: a `declared` output can be any seam, and the sheet's check parses the string. I did not add one port per cut, which would have changed the face's Grammar.
- **sheet ← face, the Programs themselves.** A slot `faces` takes `program("face", { dialect: "face" })`, so a face is held by name, not by value. Each box names its face with `ref("face")`, so a text in a face the sheet does not hold is B003 by the kit.
- **sheet → nothing.** The sheet has no output and no Event; its state is its lines.

## Deliveries

Each line below makes a Program reach another. Every play has the same pattern: hold each face, build the sheet, then compose.

play1.js:
- `.faces(serif)` in `sheet("page")`: holds the face Program in the sheet, so the boxes can name it. Holding runs nothing, so the glue also has to `.part(serif)` it.
- `face: serif` in each text box: a box's text names its face by the Program itself, which the kit turns into its name. I had written the name as a string first, and the kit refused it with "pass the Program itself, not its name".
- `.part(serif).part(page)`: both parts run.
- `.wire(serif.out.measures, page.in.measures.Serif)`: the face's measurements go to the sheet's input for that face. Written with the face's own name, since the member is named by it. A wire, not a call, because a face's measurements change over time and only a wire carries a value that changes while the parts run.

play2.js: as play1, with `.faces(sans)`, `.part(sans)` and `.wire(sans.out.measures, page.in.measures.Sans)`. Serif carries the headline; Sans carries the two columns.

play3.js: as play2, with a third face `mono`, `.faces(mono)`, `.part(mono)` and `.wire(mono.out.measures, page.in.measures.Mono)`.

The weights are not wired anywhere: the check reads them from the held face, at build time.

## Facts about another Program

- **The face's weights, read in the sheet's check** (`sheet/sheet.grammar.js`, the `G003` check). Read as `ctx.programs[b.face].out.weights.value`, guarded by `b.face in ctx.programs`. It can: the value is declared, so the check sees it once the face is built. The guard was needed: without it, a text in a face the sheet does not hold also gave D037 at my line.
- **The face's name, in a box.** Read from the box's `face` field, which the record holds as the Program's name. It can: the kit does this.
- **The face's measurements, at run time** (`sheet/sheet.runtime.js`, `inputs.measures[box.face]`). Read by name from the step's inputs. It can: a face the sheet holds and the glue wires always arrives. A face that is not wired is refused at composition (S113), so it never reaches the step.
- **The face's cut count, the family name, the cut's slant**: not read by the sheet.

## Where the pages made me guess

- "Keep the line-breaking rule simple (for example, an average width worked out from the measurements)": I guessed one character's average advance is `size * 0.3528 * (xHeight / unitsPerEm)` millimeters, and that a box's inner width is its outer width less its margin on each side, split equally across `across` boxes, with `down` boxes getting the full inner width. A long word is not split, so it may overflow its line.
- The task names no page width, and line breaking needs one. I added a `width` slot to the sheet, in millimeters, a key of my own Grammar. The plays set it to 180 or 200.
- The weights shape: I bounded a box's `weight` to 100 to 900, the same as the face's own check, which the task does not state for boxes.
- Clock: `clock: () => ({ tick: 1 })`. The pages do not say what tick length a layout wants; I chose one second, and the face ticks every half second.
- Error codes: I used `G001` to `G003` for the sheet's own checks. The pages say "one letter of your own" and do not list which letters are free; the kit accepted `G`.
- I wrote the three plays' default export as `() => …`, not `($) => …` as the pages' examples have it. It ran with no complaint. The glue has no params, so I took `$` as unused.
- I did not use `.show`, because nothing is drawn: "Leave what a screen shows out". The check passed without it.
- The page says a ref inside a nested value "takes the Program itself, … never its name as text" (API.md, the `program()` bullet). I had read the `ref` bullet as meaning the name, and the kit's B004 corrected me. My misreading, but the sentence is in the `program()` bullet, not beside the `ref` example.

## What I wanted to write and could not

- **Verify the line breaks.** `wb run` prints diagnostics and part states only (its `--json` report too: `parts`, `views`, `played`, no state). The `text(state)` the sheet defines is not printed by any verb I was given. So I know the three plays run for four seconds with no stop and no diagnostic, which means the step ran and its inputs arrived; I do not know what lines the sheet made. A verb that prints a part's `text(state)` or its state at an instant would close this.
- **A test of the runtime.** The package-test runner runs one example alone, and a required value input from another Program has no wire there, so I could not write a test that feeds `measures`. I did not write one.
- **A list of weights with no bound.** `list<T, max>` needs a max; a face's cuts have no max. I used a string.
- **A check on a held Program's record.** `ctx.programs` gives what the face's language declares, not the record. The `declared` output is the way the page gives for it, and it worked; the only gap is the one above.
- **A box as a sum type**: I wanted `oneOf` between a text box and a group box, so that "text and boxes" would be a B004 by shape. I did not try it. With `oneOf`, the `margin` would be repeated in each branch, and I chose one flat shape with a check (`G001`) instead. Untested.

## Who is in control

- The face's author sets the face's measurements and its weights. A sheet reads both when built and when run, so a face edited by a person changes the sheet's lines on the next step, as the task asks.
- The play author sets which faces a sheet holds and what its boxes say. The face's name is that author's choice; a held Program's name must be a JavaScript identifier, which the kit's B004 rule states (I did not test a hyphenated name). The same name is the sheet's input name for that face. A sheet's author cannot change it by editing one line.
- The sheet's author sets the line-breaking rule, the one-second tick, and the 0.3528 millimeter-per-point constant, in `sheet/sheet.runtime.js`. A play author who wants another rule has to edit the package.
- Composition refuses a face with no wire to the sheet (S113), so a face's measurements cannot be left out silently in a play.
- The kit's `check.sh` writes `log.jsonl` in this folder, which is the kit's own log, not mine. I left it.
- The face's `weights` output is known only when the face is built, so the sheet's weight check reads what the face has at that build, not at run time.

## Mistakes refused

The six mistakes from `task.md`, each tried in its own file and then deleted. Messages copied from the kit's output:

1. **Text set in a face the sheet does not name** (`face: mono`, with only `serif` handed over): `B003 … sheet 'page', .page: argument 1, key 'down', item 1, key 'face': this Program holds no face 'Mono'. fix: hand the Program over, before or after this call: .faces(Mono)`. Before the guard in the weight check, this also gave `D037 … a check reads ctx.programs.Mono, and ctx.programs has no 'Mono'`; I fixed that, and it no longer appears.
2. **A weight the face does not have** (weight 500, face Serif with cuts 400 and 700): `G003 … argument 1, key 'down', item 1: face Serif has no weight 500; it has 400, 700`. `fix: write one of 400, 700, or give the face a cut of weight 500`.
3. **A Program that is not of the face language** (`.faces(other)`, with `other` a sheet): `B004 … sheet 'page', .faces: argument 1: 'other' is a Program of the sheet language, and this takes only a Program of the face language`. `fix: pass a Program built with the face package's builder`. It also gave a `B003` for the face the sheet then lacks, which is a consequence of that refusal.
4. **A box that holds text and boxes** (`{ face, size, weight, text, down: [...] }`): `G001 … argument 1, key 'down', item 1: a box holds text or boxes, not both`. `fix: move the text into a box of its own, inside this one, under across or down`.
5. **A margin below zero** (`.page({ margin: -2, … })`): `B004 … sheet 'page', .page: argument 1, key 'margin': -2 is below its min, 0`. `fix: give a value of at least 0`.
6. **A face whose measurements never reach the sheet** (the `.wire(serif.out.measures, …)` line removed in a play): `S113 the required input page.in.measures.Serif ({ unitsPerEm: f64, ascent: f64, descent: f64, xHeight: f64 }) has no wire. fix: wire one: .wire(<part>.out.<port>, page.in.measures.Serif)`.

The three plays (`play1.js`, `play2.js`, `play3.js`) check clean, and `./check.sh` reports only that this file was missing until I wrote it. Changed packages: `face/` (new `weights` output in `face.dialect.js`, a row in its README, rehashed) and `sheet/` (new, hashed).
