# REPORT

Nothing was run. Every file was checked by reading against `docs/kit/START.md`, `docs/kit/API.md`, `docs/kit/docs/codes.md`, `docs/kit/docs/record.md`, `docs/kit/docs/names.md` and `draft-api.md`. I did not read `docs/kit/define/README.md` or the other pages under `docs/kit/docs/`, because the snippets I needed were in the pages above.

## 1. Difficulty

3 of 5: the screen's shapes, the held Programs and the handles all fit the draft as written; what does not fit is a delayed wire into a knob, which the kit's param wire cannot take (section 6).

## 2. Programs and handles

- **Programs:** every part is a Program passed to `.hold(<part>)`, which the draft's `program("part")` declares. Nothing names a part by text.
- **Handles:** all part references are draft handles. `handle("out", { of: "part" })` is the source of a connection; `handle(["in", "param"], { of: "part" })` is its target; `handle("view", { of: "part" })` is a view placed in the screen. So `beat.out.hit`, `lead.in.note`, `lead.param.level`, `lead.view.keys` are all handles, checked by the kit.
- **Text fallback:** only the screen's own two things, `"text"` and `"problems"`, are words, not names of parts. They are members of an `enumOf`, not text resolved by my checks. No part is ever a text address.
- **Knob:** the task says "knob". The draft has no knob side, so I mapped a knob to `param`. This is a guess (section 4).

## 3. Structure and spelling

- **Named shapes, a nested literal.** Three names: `cell` (`{ share, of }`), `thing` (a view handle, `"text"`, `"problems"`, or an arrangement) and `arrangement` (one key per kind: `column`, `row`, `tabs`, each a `listOf("cell")`). `thing` reaches `arrangement`, which reaches `cell`, which reaches `thing` under the key `of`, so the cycle goes only through an object key and a `listOf`, as the draft's D036 wording asks.
- **Why a literal, not calls.** I weighed the draft's `call` form. A call needs a named object shape per kind, and the call's child is a call, a name, a handle or a Program. A bare `"text"` in a call is then read as a name, which I did not want to rely on. The literal reads top to bottom and matches the Program's shape exactly, so I wrote the nested value as a literal with handles inside.
- **The screen's root.** `.arrange(<arrangement>)` is `once` and `required`; a `data("arrangement")` argument. The root's arrangement is the outer layer, so a screen of "four arrangements deep" is four nested `column`/`row`/`tabs` objects, counting the root.
- **Depth.** No depth cap: the draft's `data(<shape>, { depth })` is optional and I did not set it, so "any depth" is kept. The kit still refuses past 64 levels (draft, Part 1); I did not test that.
- **Connections.** `.connect(<from>, <to>, { delay: true }?)`, with `opt(data({ "delay?": "boolean" }))` for the option. The delay is only recorded, not sent to the kit (section 6).

## 4. Where the draft or the pages made me guess

1. **Knob = `param`.** The task says "Knob `level`". The draft lists sides `"out" "in" "frame" "param" "view"`, and API.md says a `param` is a param the Program declares with `.param("<p>", { value })`. The tone page is not in the kit, so I do not know whether `level` (a method, `.level(0.5)`) is a param. I wrote `lead.param.level`. If `level` is a method and not a param, the kit's B003 will refuse example 3, and there is no side for it.
2. **Event seam text.** The check reads `ctx.programs[part].out[port].seam`. The draft says the port is `{ seam: "<seam as text>", note }`, and API.md spells an event seam `Event<{ … }>`. I assumed an event output's seam text starts with `Event`. The steps page is not in the kit, so I did not see `hit`'s seam.
3. **Delayed knob wire.** API.md says `.wire(…, { delay: true })` is a wire option, and also that "A wire into a param, `.wire(<part>.out.<port>, <part>.param.<param>)`, takes no options". I used `{ delay: true }` on a knob connection anyway. That is my own record key; the kit's param wire does not accept it.
4. **Check on a missing member.** The draft says `ctx.programs` is checked "only when every one of them built", but not what happens to my check when the handle names a missing port (B003 at the call). I guarded the check with `?.` so it does not throw if the port is absent.
5. **`problems` vs `diagnostics`.** API.md's generated views are `editor, diagnostics, controls, params, readouts, traces, state, text`. The task says "its problems". I used the task's word, `"problems"`, and wrote no mapping to `diagnostics`.
6. **Error code letter.** `codes.md`: "one letter of your own and three digits … `B C D H J K L N P S U V W` are reserved". I chose `X`, which is not reserved. The codes are `X001`, `X003`, `X004`.
7. **B016 is used twice.** The draft's "A file with several Programs" says a Program opened and never handed over is B016. `codes.md` says B016 is "the root opened twice". Two meanings for one code. I used the draft's meaning in section 7 and did not write a check of mine for it.
8. **A page the kit names is not in `docs/kit/`.** START.md and API.md point to `compose/README.md` for `.wire`, `.show` and the wire options. It is not in the bench folder, so I could not read it. I used API.md's sentences only.
9. **`$`.** The START snippet is `export default ($) => …`, but this language has no params. I kept `($) =>` to match the snippet, and it is unused.

## 5. What a check of mine needed from a held Program, and whether it could read it

- **`connect` check (X001, event to knob):** needs the source's port seam as text, `ctx.programs[<from.part>].out[<from.name>].seam`. The draft gives this ("a port is `{ seam, note }`"), so I could read it in principle. I could not verify the exact text for `steps`' `hit` (section 4, item 2).
- **`arrange` check (X003, X004):** needs nothing from a held Program. It reads only the screen's own arrangement, where a view handle's record `{ part, side: "view", name }` is enough to tell two placements apart.
- No check needs a held Program's record, `environment`, or runtime.

## 6. What I wanted to write and could not

1. **A delayed connection into a knob.** I wanted `.connect(beat.out.position, lead.param.level, { delay: true })` to reach the kit as a wire with `delay`. API.md says a param wire takes no options, so the delay is not passed on. The smallest change: let a param wire take `delay: true` (API.md, Seams: "A wire into a param … takes no options").
2. **A knob as a handle.** If the tone page's `level` is a method and not a param, there is no handle for it in the draft. The smallest change: a `knob` side, or a rule that a builder's method is a `param` handle.
3. **"Every view of every part" as a rule.** Example 3 shows all five views, but the screen cannot require it: examples 1 and 2 show only some views, and nothing says which views a Program must show. I left it as a reading check of example 3 only.
4. **A `calls` form for the arrangement.** See section 3: I did not write it, because a bare word like `"text"` in a call child is a name in the draft's wording.

## 7. Mistakes refused

Mistakes are not written as files; they are refused as follows, on paper.

| `task.md` mistake | How it is refused |
|---|---|
| A port, knob or view its part does not have | The kit, by the draft's handle rule: `handle(...)` checks the member; a missing member is B003 with did-you-mean and the members it has. A view name not in the Dialect is the same. |
| An output connected to an output | The kit, by side: the target is `handle(["in", "param"], …)`, so an `out` handle is B004 "a side the place does not take", naming both sides. |
| An event output connected to a knob | My check `X001` on `connect`, arg 1: "`<part>.out.<port>` is an event, and a knob takes a value", with a tip to write an input instead. Needs the seam text (section 5). |
| A part used that the screen does not hold | The kit: `handle(…, { of: "part" })` for a Program not held is B003, resolved forward. A Program opened in a `const` and never handed to `.hold` is B016 (draft's meaning, section 4 item 7). |
| A view placed twice | My check `X004` on `arrange`: the walk collects `"<part>.<view>"` for each view handle and reports a repeat. |
| An arrangement holding nothing | My check `X003` on `arrange`: an empty `column`, `row` or `tabs` list is reported. The shape allows an empty list (a `listOf` may be empty), so the check is needed. |
| A share of zero | The kit: `data("number", { above: 0 })` in the `cell` shape refuses 0 with B004 at the call (a value on an `above` bound is B004, draft and API.md). |
