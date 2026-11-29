# REPORT

## 1. Difficulty

**3 of 5.** The Dialect and Grammar were quick to get building; the hard part was that the task's vocabulary (knobs, views, panes, a log, a transport) only partly matches the kit's, so most of the design went into deciding what each word means.

## 2. The design in ten lines

1. A client is one Program: `client("<name>")`, with `use("<package>")` lines naming the packages it uses (checked against a catalog in `client.dialect.js`).
2. `.program("<name>", "<package>")` opens a program; it takes `.text(...)` and a required `.editable(true|false)`.
3. Page knobs are `.knob("<name>", { min, max, value, size? })`; `.drive("<page knob>", ["<prog>.<knob>", …])` feeds one page knob into program knobs, and must sit inside the package's own range.
4. Wires are `.feed("<prog>.<output>", "<prog>.<input>")`: an output starts it, an input ends it, kinds must match, one wire per input.
5. Each `.pane("<name>", { side, arrange, show })` places a side (`left | right | top | bottom | fill`) and one arrangement (`column | row | tabs`) over a flat list of `show` items.
6. A `show` item is `"<prog>.<member>"` where member is a package view, a program knob, a value output (readout), or a generated view (`editor`, `problems`, `log`, `reset` on editable programs); or a bare name: a page knob, or `transport`.
7. `.transport("pause-and-scrub")` declares the shared pause-and-step-back control; `.start("running"|"paused")` sets the start.
8. `.failure({ message, alone })` declares what a broken run shows.
9. Root `check` cross-checks every reference against the catalog and the other declarations, with codes `X001`–`X014`; the kit's own `B` codes cover names, duplicates and required slots.
10. The catalog (`PACKAGES`) is hand-written data: each package's views, knobs (with ranges), and inputs and outputs, each `event` or `value`.

## 3. Per client

1. **The usual** — fits.
2. **The usual, altered** — partly fits: the problems and the log cannot share one place, one shown at a time (no nested arrangement). The file carries a `// REFUSED:` comment; the problems list sits under the text and no log is placed.
3. **A synth** — partly fits: each voice's cutoff sits under its face, not beside it (no nested arrangement). Everything else fits, including the single tabbed editor over five texts and the depth knob driving three voices.
4. **A classroom page** — fits.
5. **A player** — fits: no editors or problems are placed; the fill pane holds grid, meter and a large level knob; `start("running")`; `failure` shows "Something went wrong" alone.
6. **My own (a two-student classroom)** — fits. The teacher's graph and area readout sit across the top, two student panes sit left and right, and one zoom knob and one transport drive all three graphs.

## 4. Decisions

- **Packages as a catalog in the Dialect file**, not a Grammar construct. Reason: a package is meaning (its kinds and ranges), not written syntax. Passed over: a `package` construct with declarations inside each client.
- **`use` + `ref("package")`** so a program names a package the way the kit names any declared thing. This gives B003 with a did-you-mean for free; my `use` check adds the catalog test.
- **Flat panes**, one per side, with one arrangement each. Passed over: a nested layout tree (a construct per arrangement). Reason: a fixed-depth nest needs a separate child construct per parent, which was awkward and would still not recurse. The cost is the two partial clients.
- **Page knobs and program knobs are separate.** A program knob can be shown directly (`main.zoom`); a page knob is declared and driven. Passed over: a single kind of knob.
- **`reset` is a member of an editable program**, not a root button. Reason: a reset belongs to a text.
- **Transport is a root setting, shown by the bare name `transport`.** The time slider, pause and step-back are one shared control, which matches the core's single clock.
- **Two-argument decl slots for `feed` and `drive`** (`args: [data("string"), data("string")]`, `[ref("knob"), data("string[]")]`), not one object argument. Reason: the call reads `.feed("a.x", "b.y")` as the task describes it. The record is a list of pairs (checked by logging, then removed).
- **Error letter `X`.** The kit reserves more letters than `codes.md` says (see §5).
- **Partial files** keep a valid Program and a `// REFUSED:` comment naming the part left out.
- **Player's "alone" flag** is a boolean on `failure`; I did not add a separate broken-state concept.
- **Knob `size`** (`"normal" | "large"`) is a key of my own grammar, not a kit key, for the "large" level knob.

## 5. Where the documentation misled me

- `docs/kit/docs/codes.md`: "`code`: one letter of your own and three digits. `B C D L N P S U V` are reserved, and `ctx.error` with one throws." The kit rejects `H J K W` too (`a check's code 'K003' must be the Dialect's own letter and three digits, not one of B, C, D, H, J, K, L, N, P, S, U, V, W`). I used `K` and every Program failed with C005 until I changed it.
- `docs/kit/docs/record.md`: "Any other decl slot becomes a list of its calls' arguments." It does not say what a multi-argument call looks like; it is a list of per-call arrays, which I found by logging, then removed.
- `docs/kit/START.md` links `compose/README.md` and `page/README.md`; neither is in the folder. That is intended (task.md), so I report it only as a gap in what I could read.

## 6. What I guessed

- **All package knob ranges** (`zoom 0.1–10`, `cutoff 20–8000`, `depth 0–1`, `level 0–1`) and the page knob ranges I chose. task.md names the knobs but gives no ranges.
- **Program texts** (`y = x * 2`, `note ramp`, `step 1 0 1 0`): the packages' languages are not described, so the strings are placeholders; the check does not read them.
- **Package members**: that `plot` has the view `graph`, `voice` has `face`, and so on; the input and output *kinds* (`event` or `value`) only; no frames or units.
- **The kit's `problems`** = the task's "problems"; I named the generated views `editor`, `problems`, `log`, `reset` myself.
- **`pause-and-scrub`** means "pause, and move back and forth in time" as one control.
- **Program names**: `lead`, `pad`, `bass`, `keys`, `mix`. The task says "one `mixer` program" with no name.
- **Editable**: I made it required on each program, so a reader always sees it.
- **`failure.alone: true`** means the page hides everything else when a run breaks.

## 7. Gaps

Smallest first. Each names the client that needs it and the smallest change that would let me say it.

1. **Nested arrangement** (clients 2 and 3, and client 6 would want it too). A pane's `show` holds one arrangement. Smallest change: allow a `show` item to be a nested group, one level deep, with its own arrangement.
2. **A `log` view.** Client 2 needs the problems and the log in one place. The kit's generated views list (`editor, diagnostics, controls, params, readouts, traces, state, text`) has no log. Smallest change: name a `log` generated view, or give the core's log a view.
3. **A transport view** (pause, step back, a time slider). Clients 1–4 and 6 need it, and the generated list has no such view. Smallest change: a generated `transport` view with a slider over the recorded span.
4. **A reset view** (put a program's text back to its starting text). Clients 4 and 6 need it. Smallest change: a generated `reset` view, plus the core's starting text as a fact.
5. **Package declarations as data.** Every client needs the packages' declared views, knobs (with ranges) and ports, and the kit has no way to read them except by writing each package. I hand-copied them into a catalog. Smallest change: a way to hand a Dialect or Grammar a package's manifest declarations.
6. **Knob ranges and kinds in packages** (client 3 and 4). A page knob's range must sit inside a package's range; the kit does not expose the package's range to a Grammar check. Same fix as 5.
7. **A size or layout key on a Control** (client 5, "one large level knob"). `defineUI` controls have kind keys but no size. Smallest change: a `size` key on the number kind.
8. **Whether a wire needs an input at all** (not a client gap; a checking gap). A value input left unwired (for example `mix.c` in a three-voice synth) is not refused, since no rule says every input must be fed.

## 8. What the core must offer

Facts and actions my language needs, that task.md does not list:

- The **starting text** of each program, to restore it on reset.
- The **recorded span** (the earliest and latest moment), to bound a time slider and to say how far back a step can go.
- A **guard on edits**: the core (or host) must refuse a text change for a program whose `editable` is false, since the page alone does not enforce it.
- The **knob ranges** of each package, as data available to a client's check (see gap 5).
- Whether the **run is broken**, and its message, as a fact the page can show alone (task.md lists "broken", but not the message).

## 9. What it cannot say

- **A nested layout** of any depth: a face beside its cutoff, or a problems list sharing a place with a log, inside a column.
- **Sizes**: "left 40%" and the like. Panes take a side and an arrangement only.
- **A view repeated** in two places, or a program shown more than once.
- **Conditional display**: a problems list shown only when there are problems.
- **Knob mappings** other than the package's own range (a logarithmic cutoff, a scaled depth).
- **Units or frames** on values: all values are one kind, so a plot's area can wire into a mixer input without a check.
- **Cycles in wires** are not refused; a wire back into an earlier program is allowed.
- **Empty program texts** are accepted; the kit's shape check accepts a string of any length, and I did not add a rule.
- **A title or description** for a client.
