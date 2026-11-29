# Report

## 1. Difficulty

**2.** The language fell out of `name`, `ref` and checks with no lambdas at all, but the one thing a client language most needs, knowing what each package declares, the kit cannot supply.

## 2. The design in ten lines

1. `client("name")` is one flat chain: there are no child constructs and no lambdas.
2. `.program(id, package, startingTextFile, "locked"?)` declares each running program.
3. `.wire("prog.output", "prog.input")` joins programs.
4. Leaf parts are named: `.editor(id, prog…)`, `.problems(id, prog…)`, `.view(id, "prog.view")`, `.readout(id, "prog.out")`.
5. Controls are parts too: `.knob(id, "prog.knob"…)`, `.transport(id, "pause"|"back"|"time"|"restart"…)`, `.revert(id, prog)`, `.trigger(id, "prog.eventIn")`, `.log(id)`.
6. `.row(id, part…)`, `.column(id, part…)` and `.tabs(id, part…)` hold parts by name; tabs show one at a time.
7. An editor with several programs switches among them; one knob with several targets moves them together.
8. `.title(part, text)` and `.large(part)` are the only presentation words.
9. `.page(part)` names the outermost part; `.opens("running"|"paused")` is required.
10. `.whenBroken(line)` replaces the whole page with that line when the run breaks.

## 3. Per client

1. **The usual:** fits.
2. **The usual, altered:** fits.
3. **A synth:** fits. Equal ranges for the three depth knobs are not checked.
4. **A classroom page:** fits. The one time slider moves both because the page has one run.
5. **A player:** fits. "Large" is a hint with no exact size, and "fill the page" is the default meaning of `column`.
6. **Own (a reference-against-draft sound bench):** partly fits. The faces and knobs cannot follow the text the editor is showing.

All six build clean under `./check.sh`. No page was run, so nothing about appearance or behaviour is verified.

## 4. Decisions

- **Package declarations are a hand-copied table in `client.grammar.js` (`PACKAGES`).** This is a stand-in, not a solution: a new or changed package means editing the language, and nothing checks the table against a real package. I passed over having each client restate what it uses, because then "a name no package declares" would only be checked against the writer's own claim.
- **Layout is named parts that refer to each other.** I passed over nested data, which has no recursive shape, and nested child constructs, which have no way to nest to any depth.
- **Parts may be declared in any order; programs must be declared before `"prog.member"` strings that use them.** Those strings are checked at the call, so the error lands on the right line.
- **Endpoints are `"program.member"` strings with my own checks.** `ref` cannot reach a member of a particular package.
- **`locked` belongs to the program, not the editor.** One flag then also governs `revert`.
- **`.opens` is required.** I passed over a default that a writer would have to remember.
- **Each program, view, knob, transport control, revert target and trigger input appears once.** I passed over allowing two controls for one thing. A `.readout` or `.log` may repeat, since neither changes anything.
- **A knob may link differently named knobs.** Requiring equal names would be arbitrary, and ranges are unknown either way.
- **Programs may be hidden, unwired or without an editor.** The player needs this.

### Mistakes refused

Each was tried with a throwaway Program, then deleted.

| Mistake | Code |
|---|---|
| Unknown package | E001 |
| Unknown program in `"prog.member"`, or not that form | E002 |
| Unknown program in `.editor` and the like; unknown part | B003 (kit) |
| Member the package does not declare | E003 |
| Wrong sort: view as readout, output as wire target, knob as wire target, and so on | E004 |
| Row, column or tabs with fewer than two parts; empty editor and the like | E005 (row tried) |
| Same item twice in one call | E006 |
| Part placed in two containers | E007 |
| Program in two editors or two problems lists | E008 (editor tried) |
| Event wired to value | E009 |
| Input fed by two wires | E010 |
| View, knob, transport control, revert or trigger given twice | E011 |
| Revert of a locked program | E012 |
| Second title or second `.large` on a part | E013 |
| The page part held by a container | E014 |
| Part declared but not on the page (this also catches cycles off the page) | E015 |
| Opens paused with no pause control | E016 |
| Duplicate name; missing `.page` or `.opens`; unknown transport word; `.split` | B002, B005, B004, B009 (kit) |

The `rejected` words `stack`, `slider`, `button`, `connect` and `text` were declared but only `split` was tried. The "missing `.program`" refusal (`required: true`) was not tried either.

### Mistakes not refused

- **Wire between incompatible values or event records:** the packages' types are not available.
- **Linked knobs with different ranges:** ranges are not available.
- **Starting text file that is missing or in another language:** a Program's file path is just a string to the kit.
- **Feedback loop among wires** (`mix.mix` to `mix.a`): the task does not say whether the core allows it. I could have refused it in a check, but did not want to guess.
- **A `.trigger` for an event that needs fields:** the fields are unknown.

## 5. Where the documentation misled me

- API.md, "Slot options": "the code is one letter of your own and three digits (not `B C D L N P S U V`, which the kit keeps…)". `docs/codes.md` says the same. `define/codes.js` reserves more: `["B", "C", "D", "H", "J", "K", "L", "N", "P", "S", "U", "V", "W"]`. A writer who chose `W` for "wire" would hit a throw.
- API.md and `record.md` do not say what `call.args` or the record holds for `rest()` after `name()`, in particular with one item. "one argument stands bare … more arguments after `name(<ns>)` make a list" leaves it open. I flattened to cover both.
- `codes.md`: "`suggest`: a list of names. It appends its own "Did you mean 'x'?"". It appends with only a space, so a message needs its own full stop. The page does not say so.
- Nothing misled me otherwise. Most of API.md is about lambdas, runtimes and views, none of which this language uses.

## 6. What I guessed

- A Dialect with `slots: {}` and no state is legitimate. It is accepted, but no page says so. `text()` returns a fixed sentence because there is no run state to print.
- A program's starting text is a file beside the client, named by a string such as `"lead.voice"`.
- `revert` restores that starting text.
- All programs on a page share one run and one clock, so one transport covers them all.
- A knob or view name is unique within its package. My table lets one name have only one sort per package.
- Usual clients open running; the task says so only for the player.
- The log is one log for the whole page.
- `whenBroken` replaces everything, controls included.
- Without `whenBroken`, the client shows breakage in some default way.

## 7. Gaps

Smallest first.

1. **An option after a `rest()`** (client 5, sizing a container or knob). `rest` must be last, so `.large(part)` is a separate call. Smallest change: allow a trailing options object after `rest`.
2. **A root check cannot point at a call** (all clients, E014 to E016). Errors about unplaced parts land on the export line. Smallest change: `ctx.error` takes the record key of the declaration at fault.
3. **A sound layout tree** (all clients). There is no recursive data shape and no self-nesting construct. Named parts work, but unplaced and doubly placed parts then have to be checked by hand. Smallest change: a recursive shape.
4. **A ref into another declaration's members** (all clients). `ref` cannot say "a knob of the package of program `lead`", so these are strings with hand-written resolution and suggestions. Smallest change: a dotted ref whose second namespace comes from a function of the record.
5. **A Program naming a file** (all clients, starting texts). Smallest change: an argument spec such as `file()` that the check verifies exists and the host loads.
6. **An event record's fields** (client 6, `.trigger`). The button sends an event with no fields, and a real `note` surely needs some. This depends on gap 8.
7. **Port types across packages** (clients 3, 5, 6). Wires are checked only as event or value. In client 6, `curve.area` feeds `mix.c` and nothing can say whether that is sensible. Smallest change: let a Grammar check call the kit's seam comparison on declared ports.
8. **Reading another package's declarations** (all clients; the largest). `ref("in")` sees only the language's own ports. Smallest change: the host passes each installed package's ports, params, views and ranges to the Grammar, for example as `ctx.packages`, and the check run loads them. The `PACKAGES` table stands where that would go.

## 8. What the core must offer

Beyond what the task lists:

- Create several named programs, each from a package and a starting text.
- **Take wiring** from one program's output to another's input, for events and values. The task never says the core accepts this.
- Merge an input's events from a wire and a button (client 6).
- Say what an unfed value input reads.
- Restore a program's starting text, or let the client keep it and replace the text. Say what that does to the run, knob settings and recorded history.
- Set several knobs as one recorded action, and say what a linked control shows when their values differ.
- Give each knob's range and starting value, and say whether knobs belong to the package or can change with the text.
- Give the recorded time range, and move to a later recorded moment as well as an earlier one (the time slider).
- Define "one step back": the previous moment's identity.
- Read the latest value of any value output, with a type or format so that a readout can print it.
- From a package: a view element for a particular program instance, by view name.
- Send an event to a named input, and say what record it needs.
- Start running as soon as the page opens, including whatever a browser requires before sound can play (client 5).

Locking, titles, sizes and tabs are the page's own business.

## 9. What it cannot say

A client where selecting a voice in the editor makes the face, knobs and readout beside it show that voice: no part can depend on another part's selection. Nor can it say a client where pressing "add voice" creates another program with its own strip and mixer input, because every program and part is fixed when the client is written.
