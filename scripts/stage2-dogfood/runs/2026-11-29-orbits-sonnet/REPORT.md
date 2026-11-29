# Orbits: report

## 1. Difficulty

**2.** The draft's `program()` and `handle()` fit the task directly; the work was in checking the record against a seam given only as text, and in a few unsettled points about when checks run.

## 2. Programs and handles

- **Instruments are Programs:** `.instrument(lead)` is `program("instrument")`. The Program's own opening name is the instrument's name, so it is said once.
- **A marker's target is a handle:** `lead.in.note` is `handle("in", { of: "instrument", kind: "event" })`. By the draft, the kit then refuses an unheld Program, a missing input and a value input, with no code of mine.
- **An orbit is a name as text:** `.marker("ring", …)` is `ref("orbit")`. It is a thing my own Program declares, and the draft says those have no handle.
- **The fields sent are plain data keys** (`send: { pitch: 72, velocity: 0.8 }`). The draft has no handle or shape for a port's record, so my check resolves them (section 5).
- **No fallback to text** for anything in another Program.

## 3. Structure and spelling

Named things that refer to each other, written as a flat chain. No nested value, no `shapes`, no calls.

- The structure is two levels at most and nothing in it holds itself, so part 1 of the draft has nothing to do here.
- The task names "a marker on an orbit no Program declares" as a mistake. That presumes markers refer to orbits by name.
- I considered, on paper only, markers listed inside their orbit's data. That would make the unknown-orbit mistake unwritable, but puts handles two levels down in a list. A flat line per marker is easier to write and to diff.
- `Grammar` has no child construct: a marker is one call, so a child would add nothing.
- Orbit and target are positional; `at` and `send` are keys. `send` is its own object so that an instrument's field called `at` cannot collide with the marker's.

## 4. Where the draft or the pages made me guess

1. **When a check that reads `ctx.programs` runs.** "It holds the Programs this Program holds, whatever their order in the file" (draft) against "A slot's `check` runs at the call" (API.md, pitfall 3). A slot check on `.marker` written above `.instrument` may not see the Program. I put those checks in the root's `check`.
2. **The text of a seam.** "a port is `{ seam: "<seam as text>", note }`". Is it exactly as the Dialect wrote it, with defaults and spacing? I assumed `Event<{ <field>: <type> = <value>, … }>` and parse it tolerantly.
3. **`call.args` for a `program()` argument.** The record form is given ("`{ dialect: "<its Dialect's name>" }`"), the check's view of the argument is not. I avoid it by reading `record.instrument`'s keys.
4. **`required: true` on a `program()` slot.** Neither page says it is allowed or refused. I used it.
5. **`.in.<name>` for a name the Dialect lacks.** "A member the part's Dialect does not declare: B003". I assumed reading `lead.in.nte` yields something the kit can report, and does not throw or give `undefined` (which would read as B004, "not a handle").
6. **Which code `kind: "event"` gives.** "narrows an `out` or `in` (as `ref("in", { kind })` does)". I assumed B003 naming the kind and the inputs that fit, as for `ref`.
7. **Whether the root check still runs** after a B003 on a marker. I guard against a missing Program or port either way.
8. **`tone`'s record.** Only "`{ pitch, velocity }`" is given. I guessed both are numbers, pitch a MIDI note number and velocity 0 to 1. The check reads the real types, but cannot know units or ranges.
9. **`ctx.error`'s `at` with `index`** for a slot with no `name()`: used as API.md says. I gave no `arg` beside it, since "a path into it" has no stated spelling.
10. **The task does not say** which way an orbit turns or where angles are measured from. I chose: clockwise, `at` in degrees short of the top, `0 <= at < 360`, so `at: 90` on a 4-beat orbit first plays at beat 1. Radius changes only the picture, which I did not build, and must be above 0. Tempo is not asked for, so no Program sets it.

## 5. What a check of mine needed from a held Program

| Needed | Could it read it? |
|---|---|
| Its Dialect's name, for a message | Yes: `ctx.programs.<part>.dialect` |
| Whether it has any event input | Only by testing that `seam` text starts with `Event<` |
| The field names an event input takes | Only by parsing the `seam` text |
| Each field's type, and whether it has a default | Only by parsing the same text |
| The unit or range of a field (is 200 a pitch?) | No. A seam has none; a `note` is prose |

The parser (`fieldsOf`) is about 25 lines that every language writing records to a held Program would repeat, and a wrong one passes mistakes silently or refuses good Programs. Smallest change: give a port its parsed record, for example `{ seam, note, fields: { <field>: { type, default? } } }`, and an `event` or `value` kind. Better still, a shape such as `recordFor(<handle argument>)` that the kit checks itself, with the same S202 and default rules a wire has.

## 6. What I wanted to write and could not

1. **The sending itself.** "Holding is not running … your runtime is not handed it". Ports are declared once in the Dialect, so my language cannot have an output per held instrument or per input a marker names, and a wire has no filter. One fixed `Event<{ pitch, velocity }>` output would serve only a single `tone`-like instrument, and example 3 needs two. So I declare no ports and write no runtime: the record says who gets what (`{ part, side, name }` and `send`), and nothing can deliver it. This is the largest gap. Smallest change: let a runtime push to a held handle (`events` by `{ part, name }`), or let the Dialect derive output ports from the record, with the workbench wiring them.
2. **One list of the instrument's fields as the marker's shape**, checked by the kit (section 5).
3. **My own wording for the kit's refusals** (unheld instrument, missing input, value input, unknown orbit). I cannot add "write `.instrument(bass)`" to a B003.
4. **A bound with my message.** `data("number", { above: 0 })` gives the kit's B004 and my slot check then does not run. I chose a plain `"number"` and a check, to say what to write. The cost is that the shape no longer states the bound, so a page editing the number has no range from it.

## 7. Mistakes refused

None of this has been run. "Kit" and "draft" rows are what the pages say will happen, and I have not seen the messages, so I cannot confirm they each say what to write.

| Mistake | How it is refused |
|---|---|
| A marker on an orbit no Program declares | Kit: `ref("orbit")`, B003 with a did-you-mean |
| A marker that plays an instrument the Program does not hold | Draft: B003 on the handle; a Program opened and never handed over is also B016. A variable never declared at all is a plain JavaScript error |
| An input the instrument does not have | Draft: B003, with a did-you-mean and the inputs it has |
| An input that is not an event input | Draft: `kind: "event"` refuses `lead.in.bend` (code guessed, section 4). `lead.out.audio` or `lead.param.level` is B004 naming both sides |
| A record with a field that input does not take | Mine: O006, listing the fields, with a did-you-mean and the `send:` to write. It depends on parsing the seam text |
| An orbit with no marker | Mine: O004, at the orbit, with the `.marker(…)` to add |
| A period of zero | Mine: O001 (also refuses negative periods) |

Also refused, beyond the list: a radius not above 0 (O002), a held Program with no event input (O003), an event input that takes no record (O005), a missing field with no default (O007), a value of the wrong type (O008), an angle outside 0 up to 360 (kit, B004), and no instrument or no orbit (kit, B005). Two instruments, or an instrument and an orbit, may not share a name (B002).
