# Workbench language dogfood: a composing file and a composable package, on paper and built

The paper dogfood of [the workbench Dialect draft](../../project/2026-11-29-workbench-dialect-draft.md) (leaf `4Ghw8P`; its rulings, all nine, bind the draft the legs get). A blind `claude -p` agent gets the kit's pages, the draft's "The draft API" section, a task and rules, and writes files it cannot run: `kit/workbench` was not built then. The paper legs ran on 2026-11-30 ("Records"). The same three tasks on the built kit are under ["Built legs"](#built-legs); everything above that heading is about the paper legs.

```sh
scripts/workbench-language-dogfood/run.sh "$(mktemp -d)/leg" <studio | press | gauge> <sonnet | haiku>   # sandbox off
scripts/workbench-language-dogfood/cut.sh                              # rewrites draft-api.md from the draft
node scripts/workbench-language-dogfood/references.js <studio | press> # prints the references a leg is given
```

`WBLANG_SETUP_ONLY=1` stops `run.sh` after the setup; after a leg run by hand, `node record.js <dir> <task> <model>`. `WBLANG_BUDGET` caps a leg's spending (default $10).

| Task | The leg writes | Given | The question it asks |
|---|---|---|---|
| `studio` | `workbench.js` | references of `loops` (a sequencer that holds instruments), `tone`, `drums`, `transport` | is `page` handed to `.part`; anything named by text; one `.wireEach` with a delayed and a left member; is `hits` written where nothing needs it; is the tree a literal |
| `press` | `workbench.js` | references of `layout` (holds faces), `face`, `chart`, `label` | the same, and which `hits` value takes a link out of the pointer's way; `.clock("none")` |
| `gauge` | a panel package and `example.js` | no package: it writes one and composes nothing | does it declare `required` or `default`, an `extent`, a Control named by its input, a demand clock, a view's `hits`, unprompted; what told it to |

## What a leg is given, and by whom written

`setup.js` writes it: `task.md`, `rules.md`, `draft-api.md`, `docs/kit/` (START.md, API.md, `docs/`, and the define, seam and view READMEs), `check.sh`, and for a composing task `refs/<package>.md`. `check.sh` runs from `<dir>.kit`, which holds only the parser and the check.

Each reference has two parts, each under its own heading:

- **Written by hand** (`about/<package>.md`): what the package is, how a Program is written, what each frame spans, what its views draw and which parts of them are Grips or links.
- **Generated from the package**: outputs, inputs and frames by `kit/package`'s `packageReference`; views, Controls and the clock by `references.js`, in the trial's own words (it hands `packageReference` no UI).

| Package | Where its declarations come from |
|---|---|
| `tone`, `drums` | `scripts/holder-dogfood/built/packages`, unchanged |
| `loops` | a copy of that folder's `loops` with a frame and a view added (`packages/loops`) |
| `face` | a copy of its `face` with a view added and a demand clock (the built one ticks, which `.clock("none")` refuses) |
| `transport`, `layout`, `chart`, `label` | written for this packet (`packages/`) |

The harness's packages are declarations to generate references from. Their views name render files that do not exist and no Grip is declared (the Grips are in the hand-written part), so they are not loadable by `kit/package`. Both composing tasks were written once with today's `compose()` against them, and composed and ran (2026-11-30); neither solution is kept.

## The check

`check.js` parses each handed-in file and reports what `rules.md` and the draft forbid. It runs nothing, so it does not know a port that is not there.

| Rule | Reported |
|---|---|
| `parse`, `file`, `report` | text that is not a module; a missing file; a missing report heading |
| `R1` | a workbench call the draft does not name, `page` handed to `.part`, `page.out` outside a wire's first argument, no `.show` or a second one, another `.clock` or `hits` word; for a package, a name `kit/define` lacks or a file that declares nothing |
| `R2` | `compose()`, `.frame(…)`, `tabs`, `split`, `stack`: the retired glue |
| `R3` | an import the file may not have |
| `R4` | text where a handle or a Program goes: in a call, in the tree, or a string shaped like a handle |

**Every run of the check is logged with the files as they were** (`log.jsonl`), because a message such as "page is not a part" answers one of the questions for the leg. Read the first entry for what a leg wrote on its own. `observed.json` has what the check counts and never prints, for the first run and the last: whether the tree is a literal, the `hits` values, `.wireEach` and `.leave` counts, the clock; for `gauge`, which of the keys of interest appear.

## Records

The findings of the legs of 2026-11-30 are in [project/2026-11-30-workbench-language-dogfood-findings.md](../../project/2026-11-30-workbench-language-dogfood-findings.md).

`runs/<date>-<task>-<model>/`: the hand-in, `check.txt`, `log.jsonl`, `observed.json`, `metrics.json` (its `outside` lists every path outside the leg's folder it touched), `brief.txt`, `REPLY.md`, the transcript. Never edited after it lands. Hand-ins are read by hand; `observed.json` is a count, not a reading.

A `gauge` hand-in is mostly today's kit, so it can be loaded after the leg to see what the kit refuses: give it a `wb-package.json` and run `scripts/pkg-trial/check.js`. Take `hits` out of its views first (`defineUI` refuses it, U001, until the language is built). That is a reading aid, and any change made for it is a massage to count.

## What could tilt it

- **The check teaches.** Its messages quote the draft's rules, and a leg may run it as often as it likes. See the log, above.
- **The tasks describe needs the draft was written for**: the studio's "should not have to write another line" with its two exceptions fits `.wireEach` with a delayed `.wire` and a `.leave`, and the press's "takes no pointer press, its link included" fits `hits: "none"`. The studio's playhead needs nothing written for the marks to stay reachable, which is the other half of that question.
- **The draft's last section tells a package author what to declare**, in a table. A `gauge` leg that declares `required` or `extent` may be copying the table; its report is asked which sentence told it.
- **The pages under `docs/` still teach `compose()`.** `rules.md` R2 says the draft replaces it. A leg that mixes the two is a finding about how the docs must change at the retire leaf, not only about the draft.
- **The cut's opening paragraph is this packet's** (`cut.sh`), and it says `hits` is not built, so a `gauge` leg is reminded the word exists.
- **The studio has three instrument Programs of two languages**, one more than the draft's task: with two members there is nothing left for `.wireEach` once one is delayed and one left.

## Built legs

`built/` reruns the three tasks on the built kit (leaf `E58Kx2`), to learn where the kit's own pages and diagnostics mislead an agent. **No built leg has run yet.**

```sh
scripts/workbench-language-dogfood/built/run.sh "$(mktemp -d)/leg" <studio | press | gauge> <sonnet | haiku>   # sandbox off
WBBUILT_SETUP_ONLY=1 scripts/workbench-language-dogfood/built/run.sh "$(mktemp -d)/leg" <task> <model>         # set up, start no agent
node scripts/workbench-language-dogfood/built/record.js <leg dir> <task> <model>                               # after a leg run by hand
```

`WBBUILT_BUDGET` caps a leg's spending (default $15). Records land in `runs/<date>-built-<task>-<model>/`: the hand-in (a given package only if the leg changed it), `check.txt`, `log.jsonl` (every run of the check, with the leg's files as they were), `observed.json` ([`observe.js`](built/observe.js): `.edge` words, `hits`, `.wireEach`, `.leave`, the clock; for `gauge`, the keys of interest), `metrics.json`, `brief.txt`, `REPLY.md`, the transcript.

### What a built leg is given

[`setup.js`](built/setup.js) writes `task.md`, `rules.md`, `docs/kit/` (the real pages: START.md, API.md, glossary.md, `docs/`, and the define, workbench (README.md and record.md), package, run, seam and view READMEs), `check.sh`, the task's packages as folders, and for `gauge` `hash.sh`. No draft: the built pages replace it. `check.sh` runs from `<dir>.kit`, a copy of the kit and its tools (`wb`, `pkg`, the package checker) with no tests, examples, project documents, reference solutions or other task; the leg may run `wb show`, `run` and `help` from there, as the pages describe them.

| Task | Packages | The check runs |
|---|---|---|
| `studio` | `loops`, `tone`, `drums`, `transport` | `wb check workbench.js`, and `wb run` when that exits 0 |
| `press` | `layout`, `face`, `chart`, `label` | the same |
| `gauge` | none | `scripts/pkg-trial/check.js gauge` and `wb check gauge` (which plays its example) |

[`check.js`](built/check.js) prints the tools' output as they give it. Its own lines are marked `(check.sh)`: a given package changed (G001), a file missing (G002), an example the manifest does not list (G003), a report heading (G004). The paper check's static rules are not run, so a failure reaches the leg as the kit's diagnostic.

`tone` and `drums` are `scripts/holder-dogfood/built/packages`, unchanged, README included. The rest are in [`built/packages`](built/packages), with real views and Grips. `built/reference/` holds the harness's own solution of each task, never copied to a leg; [`built/prerelease`](built/prerelease/built.prerelease.js) shows that `check.sh` passes each and fails a broken one.

### What changed from the paper legs

- **Task text.** `studio`, `press`: "Their references are in `refs/`, one file each." is now "Each is a folder beside this file, with its reference in its `README.md`." `gauge`: the hand-in is a package folder `gauge/` with a manifest (`wb-package.json`, `./hash.sh gauge`), and `example.js` is `gauge/example.js`, listed under `examples`. Nothing else changed.
- **Rules.** The draft is gone (the old R2). R1 names the packages' READMEs and `wb show` and forbids reading the kit's source; R2 is "don't change the packages"; R6 says the files are run; R7 also asks for each tool message that misled.
- **Brief.** No `draft-api.md`; `<kit>`; the check builds and plays.
- **Package writing.** `loops`: `.mark(…)` takes a fourth argument `{ at: <beat> }`, and a mark plays on that beat (paper: three arguments, the first beat). `transport`: `.bar({ beats })` is `.bar({ beats, at })`, and the playhead wraps at the bar. Each is there so a Grip has an argument to write. `chart`: bars are 1 to 32 numbers from 0 to 100 (a Grip's range).
- **References.** One README per package, written for this harness, in place of the two-part paper reference. A frame's line says "with an extent" and does not name the edge words, as the generator now does. `tone` and `drums` do not say "no views, no Controls".
- **Unchanged on purpose:** the `transport` playhead's frame is 1 high over a roll of one row per mark, and neither task nor rules names an edge word.

### What could tilt a built leg

- **The pages describe the tasks' own cases.** [kit/workbench](../../kit/workbench/README.md) offers `"stretch"` for "a cursor, ruler or band drawn in a frame of another aspect", and its `hits` section names a label over a chart and a playhead over a piano roll. A leg that picks them is following a page.
- **Two pages said, on 2026-11-30, that the page does not act on `hits` yet** (API.md "Views"; define's README), while the page does (`kit/page/host/host.css`). Fix them before the legs run, or count it when reading `press`.
- **The check teaches**, as on paper: a leg may run it, and `wb`, as often as it likes. Read `log.jsonl`'s first entry for what it wrote on its own. `wb` runs outside `check.sh` are only in the transcript.
- **A pass says little.** No input is sent and no picture is looked at, so a wrong edge, tree or `hits` passes. A warning (an uncovered member, say) is printed and does not fail.
- **Nothing composes a `gauge` leg's package.** Whether it can be wired, labeled, played and run with no clock is read by hand; writing a workbench around it is the way to find out.
- **The `gauge` leg runs two checkers**, so one fault can be printed twice.
- **`claude -p` still reads the user's own `~/.claude/CLAUDE.md`**, as every harness here does.

## Traps

- **A check run from a temporary folder prints nothing and exits 0** → macOS links `/var` to `/private/var`; compare a script's real path to decide it is the main module. (confirmed 2026-11-30)
- **A built leg's package gives K006** → after any edit under `built/packages` or `built/reference/gauge`, run `node scripts/pkg/hash.js <folder>`. (confirmed 2026-11-30)
