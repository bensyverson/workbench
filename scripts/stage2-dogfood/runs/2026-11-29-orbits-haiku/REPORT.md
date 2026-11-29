# Report: orbits

## 1. Difficulty

3 of 5: the draft's `program()` and `handle()` made the instrument and the marker's input direct to write, but three things on the pages were guesses (the check's `call.args` index, the record of a slot with no `once`, and the seam text a check must parse), and the tone page itself is not in this folder, so the seam's exact spelling is unknown to me.

## 2. Programs and handles

- **Instruments are Programs.** `instrument: { kind: "decl", args: [program("instrument")] }`. Each example holds its tone Programs in a `const` (`const lead = tone("lead").wave("sine").level(0.5)`) and hands each one to `.instrument(...)`, so none is opened and left unhanded (B016).
- **A marker's input is a handle.** `plays: handle("in", { of: "instrument", kind: "event" })`, written in each marker as `plays: lead.in.note`. Nothing is written as text such as `"lead.in.note"`, so no fallback to names was needed.
- **The orbit is a ref, not a handle.** `orbit: ref("orbit")` takes the name the orbit was declared with (`name("orbit")`), as text in the record. Orbits are ours, so they do not need a handle.
- **Import from `"tone"`.** START.md says to import only from `"kit/define"` and your own files. The draft's "A file with several Programs" section sanctions `import { <builder2> } from "<package2>"`, so the examples import `tone` from `"tone"` as `task.md` says. I took the draft's word for it.
- **Not used:** no name was written as text where a handle was meant, and no `ctx.programs` lookup was needed except in the marker's check (section 5).

## 3. Structure and spelling

- **Named things.** Orbits are a `name("orbit")` slot, so the record is keyed by orbit name. Instruments are a `program("instrument")` slot, keyed by the Program's own name.
- **Markers: a nested value, literal only.** A marker is one `data({ orbit, angle, plays, sends })` argument: `orbit` a ref, `angle` a bounded number, `plays` a handle, `sends` a `recordOf("number")` for the event's fields. The record is then `record.marker` as a flat list of these objects, which the root's check and the marker's own check read by key.
- **No calls.** I considered the call form (`marker("spin", 0, lead.in.note, {...})` with `call: [...]` in the shape) and set it aside: a marker has four positional parts, one of them a handle, and a call would put the handle in the middle where the reader has to count. The literal's keys say what each part is. I did not try the call form on paper beyond that reading, so this is a judgment, not a test.
- **Why a literal and not a helper.** A marker held in a `const` could not be edited from the page (H011), and nothing here needs that, but a literal is the form people will copy.

## 4. Where the draft or the pages made me guess

- **`call.args` index when `name()` is first.** The pages show `check(call, ctx) { if (call.args[0] < <min>) … }` only for a single unnamed spec. For the orbit slot (`args: [name("orbit"), data(...)]`) I wrote `call.args[1]` for the data, assuming the name counts as `call.args[0]`. The pages do not say.
- **Record of a slot with several specs and no `once`.** `record.marker` is written as a list of the bare objects, because `record.md` says "one spec stands bare" for a `name()` slot and "a list of its calls' arguments" otherwise, and my marker has one spec. I did not find how a multi-spec unnamed slot's record reads; I avoided it.
- **Missing slots in the record.** I guard with `record.marker ?? []` and `record.orbit ?? {}`. `record.md` says children get an empty list, but says nothing for a decl slot with no calls.
- **`arg` path.** `ctx.error(..., { arg: 0 })`: the pages give `arg` as "an argument's position, or a path into it" and show no path syntax, so I used the position only.
- **Seam text.** `ctx.programs.<part>.in.<input>.seam` is text (`"<seam as text>"`). I parse the field names out of the braces by splitting on `,` and `:`. The pages do not give tone's seam spelling. `task.md` says the input is "an event of `{ pitch, velocity }`", which is what I assumed the seam reads as: `Event<{ pitch: …, velocity: … }>`. If the real seam has a default (`= v`) or a nested brace, the parse breaks.
- **The kit's message for `above: 0`.** I did not use `data("number", { above: 0 })` for the period, because the pages do not show the B004 text, and `task.md` asks for a message that says what to write. I wrote a check instead (O001), and it also refuses a negative period. The negative case is my addition; `task.md` lists only zero.
- **Angle units.** The pages do not say. I chose degrees from 0 (the top) with `min: 0, below: 360`, clockwise is not stated anywhere and I did not encode a direction.
- **Radius.** `radius: "number"` with no bound. `task.md` lists no refusal for it, so I added none.
- **Code for a wrong `kind`.** The draft says `kind: "event"` narrows an `in` "as `ref("in", { kind })` does", but gives no code for a value input passed where an event is needed. I did not find one, so section 7 leaves that row open.
- **Helpers in a Grammar file.** `fieldsOf` is a top-level helper called from a slot's `check`. The pages say the file's helpers are visible to a Program's lambdas; they do not say whether a Grammar's `check` may call one. I assumed plain JavaScript.

## 5. What a check of mine needed from a held Program, and whether it could read it

- **The marker's check** reads `ctx.programs[part][side][name].seam` for the handle's input, to get the fields it takes. The draft gives this as text, so it can be read, but parsing it is fragile (section 4).
- **The root's check** reads only `record.marker` and `record.orbit`, both ours. It needs no held Program.
- **Could read?** Yes for the input's seam text and kind (kind is already checked by `handle`). Not for the input's field types or defaults: the seam is text, so my check cannot tell a number from a string in `sends`, and cannot tell which fields have defaults (so it cannot require a field that has none).

## 6. What I wanted to write and could not

- **Typed fields.** I wanted `sends` typed by the input's fields, so a `pitch` of `"high"` would be refused in the Grammar. The pages give no shape from a seam, so `recordOf("number")` plus the key check is what I could write.
- **Required fields.** I wanted a check that a `sends` with no `pitch` or `velocity` is refused. The seam text says which fields exist, but not which have a default, so I could not tell which ones must be present. Not in `task.md`'s list, so I did not add it, but a person would expect it.
- **Units.** I wanted `angle` as a unit-typed value (degrees), and the kit has no unit type for a plain number.
- **A code for a wrong kind.** See section 4.
- **A marker's record as a checked type with its input.** `handle` gives the input's name, but I could not ask the kit to take the input's seam as the shape of `sends` (a `data` from a handle). A declared shape from a held Program is not on the pages.

## 7. Mistakes refused

- **A marker on an orbit no Program declares.** `orbit: ref("orbit")`: B003 with a did-you-mean, resolved forward. Kit.
- **A marker that plays an instrument the Program does not hold.** `plays: handle("in", { of: "instrument", … })` with no `.instrument(…)` for it: B003, resolved forward. Kit. (If the tone Program is opened but not handed to `.instrument(...)`, it is B016 instead.)
- **An input the instrument does not have.** `handle` checks the member against the part's Dialect: B003 with a did-you-mean and the members it has. Kit.
- **An input that is not an event input.** `handle("in", { kind: "event" })` narrows the side. The draft says it does, as `ref("in", { kind })` does, but gives no code. **Not confirmed: the code is not on the pages.**
- **A record with a field the input does not take.** `marker` check O002: lists the fields the input takes in the tip, and names the extra ones in the message. Mine.
- **An orbit with no marker.** Root `check` O003, placed on the orbit's own call with `at: { slot: "orbit", name }`. Mine.
- **A period of zero.** `orbit` check O001, placed on the orbit's call with `arg: 1`, and the tip says what to write. Mine. It also refuses a negative period (my addition).

Not refused: a Program that gives a marker a text handle (`plays: "lead.in.note"`): the draft says B004 with the fix, so the kit refuses it. I did not write that mistake as a file.
