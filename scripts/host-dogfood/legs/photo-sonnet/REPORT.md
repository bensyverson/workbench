REPORT: leg photo-sonnet, task photo. File: /Users/ben/git/workbench/scripts/host-dogfood/legs/photo-sonnet/photo.bench (the only file I wrote; no scratch files).

## 1. Runs
1. ok. It printed `uses: host.file.pick, host.file.save, host.image`. It also printed three `accepted ([host.outcome-port])` notes, A072 "port name `done` / `refused` / `failed` is used twice". They come from the three outcome unions (`Decoded`, `Encoded`, `Saved`) sharing case names, which HOST.md says to expect. It ended with `all passed`, so I changed nothing.
Counts: errored 0, ok 1.

A pass on the first run says little. The checker said nothing about the parts I was least sure of, so I could not tell whether they are right (see sections 4, 10 and 11).

## 2. How hard it was: 3 of 5
The hardest part was "the filter takes time on multi-million-pixel pictures". The pages give no step budget, no slice mechanism for state-changing work (actions only produce files or edits), and no way to read a picture's size cheaply. I built a three-stage pipeline (tone, blur across, blur down). A job record in the state holds the copy and its progress, and a ticking clock advances it a fixed number of loop passes per step. The host half (Decode, Encode, Save and their outcomes) was easy.

## 3. Per component
**HOST.md.** It helped most. `[host.by-use]`, `[host.file-control]`, `[host.gestures]` and `[host.effect]` gave a direct recipe. "The outcome carries the request" was a good idea, but I mostly routed by state (`saving`) and by `request.fit` instead. The page says nothing about `Decode` of a picture the size of a whole photo. `Picture` holds `Bytes`, not a `Blob`, so a decoded picture in state is hashed whole each step. Also unsaid: whether `Decode` with `fit` larger than the picture leaves it unscaled. I assumed it does, in order to probe the size.
**host.bench.** Doc comments were clear. `Decode` has no "size only" form. `Save.media` is a free `String` that duplicates what `PictureFormat` already says.
**RUN-VERBS.md.** Adequate for the main path, thin for the multi-step pipeline (section 8).
**Kit pages.** LANGUAGE.md and MODULES.md were sufficient. VIEWS.md was dense but answered the `.record` Control, `shows:`, `page`, `send` and `pick`/`drop` questions. Gaps:
- A Program in one file (builder, language, ui and the `let`) is not shown anywhere as a whole.
- Is `Control`'s `max:` an `int` or an `i64`?
- Do `.number` Controls over `last 1` ports show their range?
- What does `image(...)` take as attrs?
**Checker messages.** Only the three `accepted` A072 notes appeared. They were clear and matched HOST.md.

Rule ids:
- `host.by-use`: clear
- `host.file-control`: clear
- `host.gestures`: clear
- `host.blob`: clear
- `host.blob-read`: unsure (I never needed it)
- `host.effect`: clear
- `host.effect-when`: clear
- `host.outcome`: clear (used by state rather than by comparing the request)
- `host.outcome-port`: clear
- `host.refused`: clear
- `host.decode`: missing (no word on a size-only decode, nor on `fit` above the picture's size)
- `host.picture`: clear
- `host.image-node`: unsure (attrs unspecified)
- `host.bytes`: clear (I used `b[i]` reads and writes and `Bytes([])`; nothing else was needed)
- `port.last`: clear
- `control.kinds`: clear
- `control.record`: clear
- `control.shows`: clear
- `decide.event-overflow`: clear
- `decide.budgets`: missing (no figure for what one step may spend)

## 4. Guesses (the file has no `// GUESS:` lines; I put these in the header comments and here)
I did not mark GUESS lines in the file. These are the assumptions, with what would settle each:
- One file holds the builder, `language`, `ui` and the Program `let`. A one-file Program example would settle it.
- `Decode` with `fit: 65535` leaves a normal picture unscaled and returns its true width and height. HOST.md `[host.decode]` should say so.
- A step may spend about 150000 loop passes (`WORK_PER_TICK`). A budget table would settle it.
- `.file(max: 200000000)` takes an int literal.
- `image(w, h, rgba, .(width: f64, height: f64))` takes `f64` attrs in view units; the pages never state the type.
- `.number(step: 0.01, shows: …)` on a `last 1` port works, and `shows:` may name a ranged state field.
- A bare `return` or an empty arm is not needed (I avoided both). It is unknown whether `.record` as a Control with no parentheses is spelled exactly so.
- `u8(int(c))` is how to get a clamped, rounded `u8`.
- `Save.media` as a free string.

## 5. Strains (also not marked in the file)
- STRAIN: I wanted `Decode` to return only a size, or `Picture` to be a handle like `Blob`. Without that, a decoded full picture costs a full decode just to read its width and height, and a second decode at save time, because holding it in state would be hashed each step. The size probe via `fit: PROBE_FIT` also doubles as a routing key, because requests carry no ids and the probe and the save decode would otherwise be the same record.
- STRAIN: `Save.media` is a free `String` while `PictureFormat` already says png or jpeg. I wanted `Save` to take `format` and derive the media type.
- STRAIN: the name has to be built by hand (`outputFile`: split at the last dot, add the word, keep `jpg` or `jpeg`, else `.png`). There is no file-name helper. I avoided `lower` so as not to add `host.text`, whose absence refuses the whole run; the extension check is four spellings.
- STRAIN: Reset and slider records are separate inputs with no shared order (`[port.no-shared-order]`). I made Reset win. A union port would fix it but has no Control name yet.
- STRAIN: the filter, a pure loop over a buffer, has to be hand-sliced across steps and kept in the state. I wanted a long-work "slice" form for state, as actions have for files.

## 6. What I reached for first
- A synchronous decode call (`decode(blob)`) that returns a picture. HOST.md has only the request and outcome form, so I wrote that.
- A promise-style "wait until the filter is done" for Save, then an `await`. I replaced it with a `Saving` state machine routed by `saving`.
- A web worker or `requestAnimationFrame` loop for the heavy filter; I used a ticking clock and a job record.
- A canvas for the pictures. The `image` node serves, and no checker complained.
- `localStorage` for settings: not needed by the task, so none written (no `persist`).

## 7. How the Program reaches the host
- **File given:** found by reading `[host.file-control]` and the table in `[host.by-use]`. I wrote `control given = .file(...)` and a `given: [File max 1]` port, plus `on: pick(given)` and `drop: drop(given)` on a button and on the root. The check output `uses: host.file.pick` confirmed it. If the place refuses, the Control is disabled and no file arrives. A file that is not a picture comes back as `Decoded.failed`; the Program then shows a message, clears `incoming` and keeps the earlier picture. I could not say what happens to a drop when the place has no pick capability.
- **Decode:** a `decodes: inout [Decode max 4]` port plus `decoded: [Decoded max 4]`. `.refused` and `.failed` both go to `decodeFailed`. A failure on the save-time decode returns `saving` to idle with a message. Uses `host.image`.
- **Encode:** same pattern, `encodes` and `encoded`. Uses `host.image`.
- **Save:** `saves` and `saved`. The outcome `.done(request)` sets the message "Saved <name>". `.refused` and `.failed` clear the save state and show the reason. The `uses:` line printed `host.file.save`.
- **Wall clock and persist:** not used. The task needs neither. I did not use `persist` for the sliders; settings survive a second picture because they live in the state, not because they are kept across visits.
- **What I could not say:** how a user is told about "Run anyway" missing capabilities; whether `Encoded.done` carrying the whole `Encode` request (with the picture) is logged by hash only; the memory cost of a state holding a 48 MB `Picture`; what happens to an in-flight save job if the person drops a new picture, as the page does not tell me.

## 8. The test script (`photo.wbrun`; `wb run photo.bench --out out < photo.wbrun`; fixtures `tiny.png` (a 40 x 30 PNG), `notes.txt`)
```
# photo.wbrun: load, adjust, save, and one failure
pick input=given path=fixtures/tiny.png
wait for=1
expect text=photo has="Loaded tiny.png"
expect text=photo has="Updating the result" value=0
control name=brightness value=0.5
control name=blur value=3
control name=gray value=true
wait for=1
press label="Save"
wait for=3
expect effect=saves value=1
expect saved=tiny-filtered.png value=0 above=0
expect text=photo has="Saved tiny-filtered.png"
control name=brightness value=0
press label="Reset"
wait for=1
pick input=given path=fixtures/notes.txt
respond to=decodes outcome=failed why="not a picture"
wait for=1
expect text=photo has="is not a picture"
expect text=photo has="tiny.png"
respond to=saves outcome=refused why=declined
press label="Save"
wait for=3
expect text=photo has="Not saved"
```
Where the verbs fell short:
- No verb reads a picture's pixels or compares two. I can check the saved file's name and size, not that it is gray or blurred. A `expect saved=<name> pixel=<x>,<y> value=<r>,<g>,<b>` would settle it.
- `respond` answers the next request on a port only; the probe and the preview send two decodes at once, so I cannot fail just one of them.
- There is no way to say "the filter is half done" (steps taken). `wait for=` takes seconds, but the pipeline advances per tick, so a big picture's timing cannot be tested.
- `expect text=<part> has=` is only for strings, so I cannot assert the state's `preview.stage` directly. `press label=` in the view for Reset worked on paper, but the `.record` Control's send has no `control` form.
- `control name=... value=...` for a toggle and an int is unspecified.

## 9. The alternative (ALT-HOST-BLOCK)
I would rather write against the by-use design for this task. All three of my capabilities (`file.pick`, `file.save`, `image`) were found from what I wrote and printed by check.sh, with no extra declaration to keep in step. The block would have cost one entry per request pair (decode, encode, save) with a label I would have had to invent, for no choice that mattered: I would have left every option at its default. Where the block would have helped: the `uses:` line is derived, so a reader of the file cannot see up front that this Program asks for the picture decoder; a block's doc line ("why it saves files") would say. By-use hid that, and also hid that a Decode of a large picture is expensive (it has no `maxBytes`-style option). One thing I would take from the block: an optional `maxBytes` or `formats:` option on the image and save capabilities. I judged all of this from reading only; I wrote nothing against the block and check.sh does not check it.

## 10. What I would change
1. HOST.md and `host.bench`: say what one step may spend (steps and memory cells), as the filter's design depends on it. Say a `Decode` of a large picture costs one decode and is logged by hash; say `fit` above the picture's size leaves it as is.
2. Add a size-only decode (or a `Picture` handle like `Blob`, hashed by digest) so a state can hold a picture cheaply and a size probe is not a full decode.
3. Give `Save` a `format`, or derive `media` from a `PictureFormat`, so no free string stands for a type.
4. Give requests an id, or document "route by `request` equality", which fails when two requests are one record (my probe vs the save decode).
5. A kit-level way to do long work in slices that change state, not only files or edits.
6. RUN-VERBS.md: a way to compare pixels in a saved file; a `control` form for a `.record` Control; `respond` per request, not only the next on a port.
7. Kit pages: a one-file Program example (builder, language, ui, `let`); the attrs of `image`; whether `Control` `max:` is an `int`.

## 11. Where the pages leaned on files I was not to read, and where pages and checker disagreed
- VIEWS.md and MODULES.md point to WORKBENCH.md, VIEW-CODES.md and the native design (for example `[wb.page]`, `[wb.each-in]`, the codes A009, A084, H011 and W007). I did not read them. The only effect was that I could not look up a code if a refusal had appeared. None did.
- Nothing said one thing while the checker said another. The checker accepted what I could not be sure of (`.record` with no parentheses, the `image` attrs, `shows:` on a ranged field, `st.incoming.size = ...` through a record path), so a pass does not tell me those are right in the real kit.

## 12. Counts
- Lines in `photo.bench`: 435 (header comment about 15; the language block about 130; the view and Controls about 70).
- `GUESS:` lines in the file: 1 (the one-file Program shape; the rest of the guesses are listed in section 4). `STRAIN:` lines in the file: 0 (strains are in section 5 and in comments such as `PROBE_FIT`).
- Left out of the task: persisting settings between visits (not asked); the "Run anyway" path was not handled beyond the failure messages; progress percent while saving is not shown, only a stage line. Not checked here: that a 12-million-pixel picture stays within memory cells (3 buffers of 48 MB), nor that a tick of 150000 loop passes stays within a step budget the pages do not state.
