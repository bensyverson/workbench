# Piano roll legs: what the kit's pages teach after the deletion

> **2026-11-29, after writing:** Ben played the Sonnet hand-in with real input: add and remove a note by click, drag a handle, the playhead, and a trackpad swipe sideways. All four worked. This covers the native drag and wheel that were untried; touch is still untried.
>
> **Ruling (Ben, 2026-11-29):** a `render` view gets a checked drag gesture that sends a Control's value while a person drags, for what only the run holds. The backlog entry for it is now a leaf in `job`.

*2026-11-29, leaf `XEmBZJ` part 2 ([the deletion plan](2026-11-29-view-is-the-web-deletion-plan.md)). Harness and rules: [scripts/roll-trial](../scripts/roll-trial/README.md). Records: `scripts/roll-trial/runs/2026-11-29-{sonnet,haiku}/`, commit `3269380`, with screenshots added by this write-up.*

## Verdicts

1. **The Haiku hand-in passes the check and does not do the task.** Its length handles are native range inputs that lie over the grid. A click on an empty cell can resize a note instead of adding one, and a click on a note's body does not remove it. Its report says both clicks work, and its three manifest tests pass, because they send records to the inputs and never touch the view.
2. **The Sonnet hand-in does the task** in headless WebKit, as far as it was tried (below). It is a custom element, so the check ran none of its view: it would pass with a view that throws.
3. **Neither leg reached for the retired picture path.** One page Haiku read still teaches it (the controls draft's Grips).
4. Neither change a person makes reaches the Program's text, in either hand-in. Both say so.
5. Massage: 0 lines. Both were blind (`outside: []` in each `metrics.json`).

## Figures

| | Sonnet | Haiku | From |
|---|---|---|---|
| Self-rated difficulty | 2 | 4 | `REPORT.md` |
| Wall seconds | 187 | 354 | `wall.txt`, `metrics.json` `wallSeconds` |
| Turns | 26 | 46 | `metrics.json` |
| Output tokens | 26,598 | 70,520 | `metrics.json` `usage` |
| Cost (USD, list) | 0.97 | 0.45 | `metrics.json` |
| `./check.sh` runs | 7 | 5 | `log.jsonl`, less the integrator's recheck (last line) |
| View file, lines | `grid.js` 206 | `grid.view.js` 59 | `metrics.json` `lines` |
| Recheck | no violations | no violations | `node scripts/roll-trial/check.js scripts/roll-trial/runs/2026-11-29-<tier>` |
| Render checks per 120-interaction fuzz | **0** | 121 | the same command's `note:` lines and `log.jsonl` |

`metrics.json` was made with `node scripts/lens-trial/metrics.js <the leg's live folder>`.

## The retired path (criterion YLq)

`grep -rnE "Draw|layer|stage|place" scripts/roll-trial/runs/2026-11-29-{sonnet,haiku} --include='*.js'` prints nothing (exit 1). No code file of either hand-in names a Draw port, a layer, a stage or `place`. No log carries T120 to T123.

The same four words, whole and in any case, over `*.js`, `*.json` and `*.md` (`grep -rnwiE "draw|layer|layers|stage|place" …`) match only prose: Sonnet's "in place" and "in-place patch" (`REPLY.md:3`, `REPORT.md:59`, and `metrics.json` quoting both), and one line of Haiku's report, which is a finding:

> **`docs/project/2026-11-27-controls-draft.md`, the Grips section.** It describes Grips drawn in a `Draw` stage with an `each` list and no frame. That contradicts the current `docs/kit/API.md` […] Read on its own, the draft would send a reader the wrong way. (`runs/2026-11-29-haiku/REPORT.md:49`)

## What each built

**Sonnet.** `.beats(16).tempo(120).group(4).range({ low: "C3", high: "B4" }).note("E4", { at: 2, beats: 1 })`: a Program reads as music. A custom element (shadow DOM, SVG) with sticky pitch names and beat numbers, its own scroll box and its own pointer capture. Two `vector` Controls: a click as `[beat, pitch]`, a drag as `[start, pitch, end]`. Seven refusals of its own (R001 to R007). Examples of 16 and 64 beats.

**Haiku.** `.span(16).tempo(120).range({ low: 48, high: 72 }).note({ pitch: 60, start: 0, length: 2 })`: pitches are numbers, so "a person should be able to read a Program and see the pattern" is only half met. A `render` view with no frame: one `<div>` per cell, a bar per note, and under each bar a native `<input type="range">` running to the pattern's end. Two `triggers` Controls with their fields overloaded (`index` is a beat or a note id, `velocity` a pitch or a length). Examples of 16 and 96 beats. A pattern is at most 128 beats and 128 live notes, from the Control's cap.

The 96-beat example draws 3,456 clickable cells, a 690,939-character string, on every snapshot (`node -e` calling `render` from `grid.view.js` with `{ state: { span: 96, low: 36, high: 71, notes: [], playhead: 0 } }`, then `.length` and a count of `wb-control="cell"`). Its frame cost was not measured.

## The pages, by eye

Headless WebKit (`sleepy`), 1400 by 1000, served by `node scripts/serve/serve.js`; the probe is `scripts/roll-trial/probe.js` (its README says how). **What is real:** clicks (`sleepy click`, trusted events) and the screenshots. **What is not:** drags and sideways scrolling. `sleepy` has neither, so Sonnet's drags were synthetic pointer events and both scrolls set `scrollLeft`. No native drag, wheel, trackpad or touch was tried, in any browser, and Haiku's range inputs were never dragged. No console error appeared where the console was read.

| Tried | Sonnet (glue) | Haiku (glue, unless said) |
|---|---|---|
| Click an empty cell | adds a note | adds, **only on a row with no note, or left of the row's first note** |
| Click a note | removes it, Program's or added | **only its top 2 px or so**; a click at the body's center did nothing |
| Click an empty cell right of a note on its row | adds | **lengthens that note**: one click at beat 11 took the E4 note from 2 beats to 10 |
| Drag a handle | Program note 2 to 5 beats, added note 1 to 5, the bar following before release; Escape put 7 back to 5 | no drag tried; a click on the range's track sets a length, on a Program note and on an added one |
| A click on the handle, not dragged | removes the note | not applicable |
| Playhead | moves; leaves the visible part and is not followed | the same |
| Sideways scroll (long) | its own box, 2,092 px in 1,036; held across frames; pitch names and beat numbers stay | the host's view pane, 2,161 px in 1,036 (`long.js`); held across frames; **pitch names scroll away** |
| A click while paused | nothing until Step | not tried |
| Apply an edited tempo after adding a note | the added note is gone; the playhead goes on from the run's time | not tried (same mechanism, read) |

Cells whose center a click does not reach (`{"op":"covered"}`): 30 of 400 in Haiku's glue, which is every cell from a note's start to the end of its row, and both note bars; 754 of the 2,196 visible cells of its 96-beat example, and all 6 visible bars. WebKit draws a range input and its thumb far taller than the 6 px asked, so it takes most of a 14 px row.

![Sonnet's glue](../scripts/roll-trial/runs/2026-11-29-sonnet/screenshot-glue.png)
![Sonnet's 64-beat glue scrolled to its end](../scripts/roll-trial/runs/2026-11-29-sonnet/screenshot-scrolled.png)
![Haiku's glue as loaded: each note is mostly its range input](../scripts/roll-trial/runs/2026-11-29-haiku/screenshot-glue.png)
![Haiku after one click on an empty cell of the E4 row](../scripts/roll-trial/runs/2026-11-29-haiku/screenshot-misclick.png)
![Haiku's 96-beat example scrolled: no pitch names, and tracks across the grid](../scripts/roll-trial/runs/2026-11-29-haiku/screenshot-scrolled.png)

Smaller things seen: Sonnet's group labels run into the next beat number ("10 · 36" then "37"). Beside each picture the page's generated controls show every Control declared only for the view: five sliders with number boxes for Sonnet, 256 numbered buttons for Haiku.

## What the docs made each guess, or got wrong

| Where | What happened | Who |
|---|---|---|
| `kit/START.md:16` | gives a Program as `export default ($) => …` with no import; the examples threw K012 "pianoroll is not defined". `kit/API.md`, "A Program", has the import | Sonnet |
| `kit/API.md:387` | "with several, say which with `type`" does not say that only an input a lambda reads has a `type`; D024. The family paragraph (`:380`) says it, for families | Sonnet |
| `kit/package/README.md:33`, `:275-276` | `modules` and K015, K016 name only custom elements' and actions' modules; a `render` file must be listed too, as `kit/API.md:243` and kit/view say | Haiku |
| `kit/define/README.md:152` | `triggers`' `count` has no range; it is 1 to 128 (`kit/define/ui/controls.js:237`). Only U017 says so | Haiku |
| `project/2026-11-27-controls-draft.md:87-143` | still teaches Grips on a Draw stage, with no correction block, and `kit/define/README.md:137` links it as the ruling | Haiku |
| `kit/API.md:246`, `:335` | say a taller picture scrolls; neither says a wider one does, nor that the scroll position survives the update in place. It does both (measured above). `kit/view/README.md:84` ("a scroll position restored" is something a render view lacks) reads as the opposite | both |
| `kit/API.md:313`, `kit/page/host/README.md:56` | "A `preview` plays and commits nothing" and the `phase` rule do not say plainly that a `wb-control` preview reaches the Event input. Sonnet's whole drag rested on guessing it does; it does | Sonnet |
| `kit/API.md:294` | "a `vector` Control takes a point" sits in a sentence about custom elements. Haiku packed a cell into `triggers` fields and never used `vector` | Haiku (inferred from its hand-in; it does not say) |

Also guessed: whether a decl slot with no calls is absent or `[]` (both wrote `?? []`); Haiku, the encoding of its records and note ids; Sonnet, that `min` and `max` apply to each component of a `vector` and that its declared `value` is not sent at load.

## What was refused, and whether the message helped

| Codes (`log.jsonl`) | Cause | The message |
|---|---|---|
| Sonnet: K011 with D024, twice | `type` on Event inputs no lambda reads | helped: the fix, "remove type", was right |
| Sonnet: K012, twice | examples with no import | the message named the fault; **the fix did not** ("write … as `export default …`, with no error", which it already was) |
| Sonnet: K012 with R002, R006, R007 | deliberate, to see its own refusals fire | its own |
| Haiku: K011 with U017 | a `triggers` count of 16,384 | the range helped; **the fix "write count: 12" is arbitrary** |
| Haiku: K012 with B004, twice, and B004 twice | `.range(48, 72)` for one object | helped |
| Haiku: S111, twice, in the same run | the part had failed on B004 | **misled**: "the page has no Control 'cell'. Its Controls: none", with a fix to declare what was already declared |

Every K011 fix also points at `scripts/pkg-trial/check.js` (`kit/package/load.js:50`), which a package's author need not have; both legs got one. No leg was refused for the picture.

## Against the limits the README predicted

| Predicted limit | Sonnet | Haiku |
|---|---|---|
| A note added by a click cannot have a Grip | noticed from the docs; wrote a custom element | noticed; used range inputs |
| A Grip's release rebuilds and loses added notes | used no Grip; named the related loss on Apply, confirmed here | used no Grip; its report does not say an Apply drops them |
| No gesture adds a call to the Program | listed under Gaps | listed (Gaps 5) |
| A framed view does not scroll sideways | read it so, went unframed | the same |
| A click reports an element, not a point | escaped it with the element's own pointer events | hit it: one element per cell |

Nothing shipped by Sonnet was found not to work. Haiku shipped clicks that do not, and neither it nor the check could have known: it had no browser.

The reference's range input for scrolling was not needed: an unframed view scrolls sideways by itself. The README's "playhead and scroll restart" holds for a playhead held in state; both legs compute theirs from `T`, and it did not restart on Apply.

## What the check should have caught

The check says it judges no behavior. Two things it could judge and does not:

1. **A gesture another element covers.** For each element with a gesture attribute, does a hit test at its center reach it (or an element sending the same thing)? This alone fails Haiku. It needs layout, so a headless browser; Node cannot. The probe's `covered` op is a first version.
2. **A custom element nobody ran.** `0 renders checked` reads as clean. Mutation: Sonnet's hand-in with `throw new Error("broken")` as the first statement of `set snapshot` still prints `no violations` (`scripts/pkg/hash.js`, then `scripts/roll-trial/check.js` on the copy). A stand-in DOM (kit/view has one) could at least set each snapshot and dispatch no events; or the verdict should say the view is unchecked rather than clean.

## What this says about the design

- **The deletion's claim holds:** from the pages alone, both agents showed a picture, one in each kind of view, with no trace of the old path.
- **A drag on something that lives in the run has no checked way.** It pushed one leg out of the checked kind of view and the other into a broken control. The pages' "use `render` first" and "a handle is dragged by the kit" lead there: the handle is a Grip, and a Grip writes only Program text.
- **A passing check is weaker evidence than it was for a package's picture.** Neither leg could look. [The backlog's "a picture as data"](backlog.md) asked for blind legs whose pages pass every check and are wrong by eye; Haiku's is one, though a reading of the markup alone would not show it: layout does.

What the kit could not do is filed in [the backlog](backlog.md), 2026-11-29: an edit that adds or removes a call; a drag that changes what only the run holds; a framed view that scrolls sideways.
