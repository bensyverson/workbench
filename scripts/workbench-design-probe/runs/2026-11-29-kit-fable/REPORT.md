# Report

## 1. Difficulty

**2.** The kit accepted a lambda-free, data-only language on the first run; the work was the design, and the one thing the kit could not do for me (resolve a name through a declared thing) had a documented fallback in slot checks.

## 2. The design in ten lines

1. A client is one flat chain of declarations; it holds no lambdas and no nesting, so the Dialect is empty of types, operations and slot conventions.
2. `.uses("<package>", { views: [...], knobs: [...], inputs: { <n>: "value" | "event" }, outputs: { … } })` states what the client relies on from a package.
3. `.program("<name>", "<package>", { text: "<initial text>", locked?: true })` runs one program; several may share a package; `locked` means a person cannot edit it.
4. A declared thing of a program is named by an address, `"<program>.<member>"`; the slot decides which kind it must be.
5. `.wire("<program>.<output>", "<program>.<input>")` feeds an output to an input: same flow (value or event), one wire per input, any fan-out.
6. A pane is one named thing on the page: `.editor(n, ...programs)`, `.view(n, addr)`, `.problems(n, ...programs)`, `.log(n)`, `.knob(n, ...addrs)`, `.readout(n, addr)`, `.transport(n, ...parts)` (`pause back slider restart`), `.reset(n, program)`, `.status(n)`, `.message(n, "line")`.
7. A knob pane naming several addresses is one control driving them all; they must be the same knob of one package, so the range is one.
8. Containers place panes by name: `.row`, `.column`, `.tabs` (one shown at a time); `.weight("<pane>", n)` is a pane's share of its container (default 1).
9. `.page("<pane>")` (required) names the top pane; `.whenBroken("<pane>")` names what replaces the whole page when the run breaks; `.start("running" | "paused")`.
10. Every pane is placed exactly once; every name is checked against what is declared above it; each refusal says what to write.

## 3. Per client

1. **The usual**: fits.
2. **The usual, altered**: fits (`.tabs` for problems/log, `.readout` for `area`).
3. **A synth**: fits. The five program texts are placeholders: the packages' languages are not described.
4. **A classroom page**: fits (`locked`, one knob with two addresses, `.transport("time", "slider")`, `.problems("problems", "student")`, `.reset`).
5. **A player**: fits, with one reading of mine: "one large level knob" is said only as a share of the row (a knob fills its pane); the language has no "large" look.
6. **One of my own** (a mixing desk for a lesson): fits. It uses every slot: locked and editable programs in one switching editor, an output fanned out to two inputs, three levels of nesting, tabs of views, a shared and a separate knob, a readout, all four transport parts, and a broken page made of three panes.

All six build and lower clean under `./check.sh` ("no violations (the definitions and 6 examples checked)").

## 4. Decisions

- **Flat named panes, placed by name; passed over: a nested layout tree** (`row(column(...), ...)`). The kit's data shapes are not recursive, and names give `ref("pane")` its B003 with a did-you-mean for free. A flat list is also easier for a small model to alter one line at a time. Cost: a page reads bottom-up.
- **Addresses as dotted strings (`"lead.cutoff"`) checked by my own code; passed over: `ref("program")` plus a second string argument**, and an object `{ program, member }`. Four positional strings in `.wire` were unreadable, and neither form lets the kit check the member. See Gaps 3.
- **`.uses` restates what a package declares; passed over: a catalogue of packages baked into the Grammar, and unchecked names.** Without the declaration, "a name no package declares" cannot be refused at all; a catalogue would tie the language to five packages. Cost: nothing checks `.uses` against the real package (Gaps 5).
- **No lambdas; passed over: a formula on a readout** (`(v) => v * 100`). The task gives an output only as "a value", so its type would be a guess.
- **`.weight` as its own slot; passed over: a sizes list per container.** `rest()` goes last, so a container taking `rest(ref("pane"))` has no room for options.
- **One control drives the same knob of one package only (E032); passed over: any knobs together.** Different knobs have different ranges and the language has no mapping.
- **One wire per input (E011), flows must match (E010); a wire from a program to itself and wire loops are not refused.** Whether a loop is legal is the core's to say.
- **`locked` sits on the program, not the editor.** A program shown in two editors is then locked in both, and `.reset` of a locked program can be refused (E035).
- **Time is one thing for the page.** The core has one clock, so a transport names no program; "one slider moves both" is the only thing sayable.
- **`.whenBroken` replaces the whole page; left out, the page stays.** Passed over: a per-pane "show when broken" flag, which cannot say "and nothing more".
- **`.start` defaults to `"running"`** (a workbench is described as live); client 5 writes it anyway.
- **A view or readout may be shown in two panes; a knob may be driven by one pane only (E031).** Two controls on one value was the "control placed twice" mistake.
- **A pane's name is its label** (a tab's title, a knob's caption). Passed over: a label option on every pane.
- **Not required: an editor per program, a transport, a pane per knob.** The player needs none of them.
- **Addressed programs must be declared above the line that names them (E002).** A slot check sees only the record so far; the alternative, checking at build, loses the line (Gaps 1).
- **Check codes use the letter `E`**, which the kit does not reserve.

## 5. Where the documentation misled me

- docs/codes.md: "**`suggest`**: a list of names. It appends its own "Did you mean 'x'?"; don't write one." With `suggest: ["lead", "pad"]` and `arg` pointing at `"led.face"`, nothing was appended and nothing said why. Suggesting whole values (`"lead.face"`) made it appear. My inference, not verified: the candidates are compared with the whole argument.
- API.md, import list: `didYouMean` is exported, and no page under `docs/` gives its arguments or result. I did not use it.
- API.md ▸ Arguments: "after `name(<ns>)`, `record.<slot>.<ns>` is that object". Read literally the key is the namespace; it is the declared name (docs/record.md says so correctly: "an object keyed by the declared names").
- API.md ▸ Arguments: "`name(ns)` declares a name. It is unique across the **whole Program** (B002)". I read this as across namespaces; a pane `mix` beside a program `mix` builds clean, so it is per namespace (docs/names.md is nearer: "two declarations of one name anywhere").
- Not misleading, but silent: whether `rest(spec)` accepts zero values (it does); whether a slot check's `call.args` includes the leading `name()` (it does, at index 0); whether `slots: {}` is a legal Dialect (it is).

## 6. What I guessed

- A client carries each program's initial text inline. The packages' languages are not described, so every `text` in the examples is a placeholder, not a real program.
- A package's knob ranges, a value's type and how a readout prints it come from the package at run time, so `.uses` lists names and flows only.
- "A way to pause and step back" is two transport parts, `pause` (which also resumes) and `back` (one step earlier); "a time slider" is a third, `slider`.
- The log is one for the page, not one per program.
- A program with no editor still has text (client 5); I marked those `locked`.
- An input no wire feeds is the package's business (a default), not an error.
- "Large" (client 5) means the share of the page.
- "The page opens running" is the default everywhere, not only in client 5.
- Line 1 of `examples/*.js` may be the import (R3 speaks of the first line only for a refusal).

## 7. Gaps

Smallest first.

1. **A Dialect for a language with no lambdas and no run still needs `numberType`, `spaces`, `targets`, `slots` and `text(state)`.** All clients. Smallest change: let `defineDialect({ name })` stand when the Grammar has no `lambda()` argument.
2. **`rest(spec)` cannot say "at least one".** Clients 1–6 (editor, knob, containers). I refuse an empty list with my own check (E020, E030). Smallest change: `rest(spec, { min: 1 })`.
3. **A construct's `check` cannot point at a call.** docs/codes.md: "its errors land on the export line". An unplaced pane (E025), a top pane inside a container (E024) and a weight on a top pane (E026) are known only at build, so they report line 2 of the file, not the pane's line. All clients. Smallest change: `ctx.error(…, { at: { slot: "<slot>", name: "<declared name>" } })`.
4. **`ref` cannot name a member of a declared thing.** `"lead.cutoff"` needs: program `lead` → its package `voice` → that package's knobs. `ref(ns)` resolves one flat namespace; `state.names` computes names but only inside a `record: "calls"` child and only at lowering. So addresses are `data("string")` with my own check, which costs forward references (E002: declare above) and the kit's own B003. Clients 1–6. Smallest change: a namespace computed from the record so far, e.g. `names: { view: (record) => ["lead.face", …] }` on the root, for `ref("view")` to resolve.
5. **No recursive data shape.** A layout tree cannot be an argument, which pushed the design to named panes. I would likely keep named panes anyway, so this is a small loss. Smallest change: a shape that may name itself.
6. **A Grammar cannot read what another package declares.** The kit has handles (`.out.<port>`, `.in.<port>`, `.param.<param>`) but only for kit/compose's glue, and no handle for a view. So `.uses` restates the package, and a `.uses` that disagrees with the real package is not refused by anything in this folder. All clients. Smallest change: an argument spec that takes a package's declarations (its manifest or builder) and offers its views, knobs and ports as namespaces to `ref`.

## 8. What the core must offer

Beyond what the task lists:

- **From a package, by name:** its views, knobs, inputs and outputs with each one's flow, readable when the page loads, so `.uses` can be checked against it and refused if it differs.
- **From a package:** each knob's range and starting value; how to print a value output (for `.readout`); a view element made for one named program (several programs of one package each need their own).
- **Connect an output of one program to an input of another** (`.wire`), including one output to several inputs. The task says the core runs programs together but lists no such command.
- **Set one knob on several programs in the same instant**, recorded as one change (the shared depth and zoom).
- **The run's earliest and latest moments, and the length of one step**, for the slider's ends and for `back`.
- **Open paused or open running** (`.start`).
- **A program's initial text kept**, or the client keeps it and uses "replace text" (`.reset`); and the core refusing nothing when a client simply never offers an edit (`locked` is the client's own).
- **Problems per program** (the task says "in each text", which suffices) and **one log for the page**.

## 9. What it cannot say

- **A client whose page sends events:** a piano keyboard whose keys send `note` to the lead voice. No pane sends an event, because a package declares an event input by name only and the language has no way to say what a record holds.
- A readout of something computed (`area × 100`, the difference of two outputs), or a pane shown only while a value is past a threshold. There are no lambdas and the only condition is "the run broke".
- One control driving two different knobs through a mapping, or with a narrower range than the package's.
- Anything about looks: a label other than the pane's name, a knob as a slider or a dial, sizes in pixels, a theme.
- A choice made by the person that changes the wiring (send `keys` to the pad instead of the lead).

## Mistakes refused (R4)

Each was proved with a one-mistake Program under `./check.sh`, then deleted.

| Mistake | Code |
|---|---|
| An address that is not `"<program>.<member>"` | E001 |
| An address naming a program not declared above (with did-you-mean) | E002 |
| A name the program's package does not declare (with did-you-mean) | E003 |
| The wrong kind in a place: an output fed to an output, a knob shown as a view, an input read out | E004 |
| A member name with a dot or empty; a member listed twice in `.uses` | E005, E006 |
| A value wired to an event input, or the reverse | E010 |
| An input fed by two wires | E011 |
| A container holding nothing, itself, or ending up inside itself | E020, E021 |
| A pane placed twice (in one container or in two) | E022 |
| A pane weighted twice; a weight on a pane in no container | E023, E026 |
| `.page` or `.whenBroken` naming a pane a container holds, or both naming one pane | E024 |
| A pane declared and placed nowhere | E025 |
| An editor, problems list, knob or transport naming nothing | E030 |
| A knob driven by two controls, or named twice in one | E031 |
| One control over different knobs or packages | E032 |
| A readout of an event output | E033 |
| A transport part named twice | E034 |
| A reset button for a locked program | E035 |
| An unknown pane, program or package (the kit's, with did-you-mean) | B003 |
| A pane, program or package name used twice | B002 |
| No `.page`; a second `.page`, `.start` or `.whenBroken` | B005, B006 |
| A wrong transport part, flow word, start word, weight out of range, missing `text` | B004 |
| `.layout .split .stack .package .param .slider .button .text .show`, each with what to write | B009 |

**Not refused, and why:**

- A `.uses` that disagrees with the real package: the Grammar cannot see the package (Gaps 6).
- An address naming a program declared *below* it is refused (E002) although it is not a mistake in a language where `ref` allows either order: a cost of Gaps 4.
- Wire loops and a program wired to itself: left to the core.
- A required input left unwired: the task does not say inputs can be required.
- A page with no transport, or an editable program with no editor: legal (the player).
- E024–E026 are refused but land on the export line, not the pane's (Gaps 3).
