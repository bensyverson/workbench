# Report

## 1. Difficulty

**2**: the draft's `program()`, `handle()` and named shapes with calls cover almost all of the language, but a few points (knobs, views, where a check's error lands) rest on guesses, and nothing the language says can be run.

## 2. Programs and handles

- **Programs:** `program("part")`. Each part is a `const` chain handed to `.part(lead)`.
- **Ports and knobs:** `handle("out", …)` on the left of `.wire` and `handle(["in", "param"], …)` on the right. I took a knob to be `.param.<name>`.
- **Views:** `handle("view", …)` inside `show()`.
- **A whole part** (`text(lead)`, `problems(lead)`): `ref("part")` inside a shape, which takes the Program value.
- **No names as text.** The two things the screen offers are node kinds of my own, not view handles, because the draft does not say that generated views (`text`, `diagnostics`) can be reached through `.view`.

## 3. Structure and spelling

- **Mix.** Parts are named things. Connections are a flat list of calls. The screen is one nested value written **only as calls**: `row`, `column`, `tabs`, `show`, `text`, `problems`.
- **Why calls:** nesting four or more deep as literals needs `{ row: [ … ] }` at every level, so two kinds of bracket to balance. Calls need one. A share goes in the options object first (`column({ share: 2 }, …)`), where it is seen before a long list of children. The draft says a literal builds the same record, but I show people only calls.
- **Every leaf is wrapped** (`show(lead.view.keys)`, not a bare handle) so any leaf can take a share and there is one spelling.
- **What I tried first:** on paper, a `cell` that also allowed a bare view handle. I dropped it because a bare handle has no place for a share, which gave two spellings. I did not try named arrangements referring to each other: the screen is a tree, and names would add words with nothing to reuse (nothing may be placed twice).
- A share left out is meant as 1. A share inside `tabs` is accepted and means nothing.

## 4. Where the draft or the pages made me guess

1. **Knobs.** API.md: "`.param.<param>` (a param the Program declares)". The task says "Knob `level`", set by `.level(…)`, not by a `.param(…)` call. I guessed `bass.param.level` exists. If a knob is not a kit param, example 3 and the knob rules fail.
2. **Params and views "the Dialect declares".** Draft: "A member the part's Dialect does not declare: B003, with a did-you-mean and the members it has." Params are declared by a Program, and views by `defineUI`, not by a Dialect. define/README.md says today "A builder does not hold its package's UI, so the handle is open (`known: false`), and kit/compose judges the name against the UI (S111)." The draft does not say how a Grammar's build gets a held package's UI. I trusted the draft that a missing view is B003. If the handle stays open, a wrong view name passes. I added no check of my own, since an empty `ctx.programs.<part>.view` would make it refuse every view.
3. **Placing an error inside a nested value.** codes.md: "**`arg`**: an argument's position, or a path into it." No page gives the path's form. I guessed an array, `[0, "row", 1]`, used with `at: { slot: "layout" }`. The draft's "A diagnostic about a node points at that node's call" does not say whether that includes my own checks.
4. **Slot checks and forward Programs.** Draft: "It holds the Programs this Program holds, whatever their order in the file", but a slot's check runs at the call, possibly before a later `.part`. I put the wire check in the root's `check` and placed errors with `at: { slot: "wire", index }`.
5. **Seam text.** Draft: "a port is `{ seam: "<seam as text>", note }`". I assumed an event port's text starts with `Event<`.
6. **An empty call.** I assumed `row()` builds `{ row: [] }` and reaches my check. The draft says a `"...<key>"` "takes the rest of the arguments" but does not mention none.
7. **A handle as a key's value in a call shape** (`call: ["show"]` where `show` is a handle) follows the draft's `<leaf>` example. I also gave each shape a key with the shape's own name, which no page forbids.
8. **An unused slot's record.** record.md does not say whether `record.wire` is absent or `[]` with no `.wire` call, so I wrote `record.wire ?? []`.
9. **A language with no lambdas.** API.md allows `defineDialect({ name: "<name>" })`. I assumed it also suits one that holds other Programs.
10. **The other languages' import names.** `"tone"` and `"steps"` are as the task says, though START.md says to "Import only from `"kit/define"` and your own files". I read that as being about the two definition files.

## 5. What a check of mine needed from a held Program

| Check | Needed | Could it read it? |
|---|---|---|
| R001, event output into a knob | the source output's kind | Yes, only by parsing `ctx.programs.<part>.out.<name>.seam` text (`startsWith("Event<")`). A `kind: "event"` or `"value"` field would be better. |
| R002, event and value mixed on an input | both ports' kinds | Yes, the same way. |
| The tips of R001 | the part's other ports by name | Yes (`ctx.programs.<part>.in` and `.out`). |
| R003, R004 | nothing held | My own record is enough. |

`handle(…, { kind })` narrows one handle by itself. It cannot say "the right side's kind depends on the left's", so a check is needed.

## 6. What I wanted to write and could not

- **A screen that runs.** The draft says "**Holding is not running.** … your runtime is not handed it and nothing steps it." `environment` and a runtime do not get `ctx.programs`, and `defineUI` has no way to place a held part's views. So the wires and the layout are checked data that nothing in the kit consumes. A workbench glue would have to be written, or generated from the record, and no page says how.
- **A delayed connection into a knob that the composer accepts.** API.md: "A wire into a param, `.wire(…, <part>.param.<param>)`, takes no options". The task asks for exactly a delayed one. My language records `{ delay: true }`, which kit/compose as documented would not take.
- **Scaling on a wire.** `beat.out.position` is "a number", and `level` is 0 to 1. I can neither convert nor check it.
- **A minimum length on a `listOf`**, so the kit refuses an empty arrangement itself.
- **My own message for a wrong child** (`row(lead.view.keys)` or `row(lead)`). The kit's B004 comes first and I cannot add "write `show(…)`" or "write `text(…)`".
- **Tab labels** were not needed and I added none.

## 7. Mistakes refused

None of this was run.

| Mistake | How it is refused | Does the message say what to write? |
|---|---|---|
| A port or knob its part does not have | Draft's rule: B003 from `handle()`, with a did-you-mean and the members | Yes, per the draft. See guess 1 for knobs. |
| A view its part does not have | Draft's rule: B003 from `handle("view")` | Per the draft, yes. **Doubtful**: see guess 2. |
| An output connected to an output | Draft's rule: the right side takes only `in` or `param`, so B004 "naming both" sides | It names the sides. The draft does not promise a line to write. |
| An event output connected to a knob | My check R001 | Yes: lists the part's value outputs and event inputs. |
| A part used that the screen does not hold | Draft: B003 from a handle or from `text()`/`problems()`; B016 if the Program is opened and never handed to `.part` | Per the kit. The draft does not show whether the fix says `.part(<name>)`. |
| A view placed twice (also a text or problems) | My check R004 | Yes. |
| An arrangement holding nothing | My check R003 | Yes. |
| A share of zero | `data("number", { above: 0 })`: B004 | It names the bound ("0 is not above 0", with a tip). |

Also refused beyond the list: events and values mixed on an input (R002), a part held twice (B002), no part or no layout (B005).
