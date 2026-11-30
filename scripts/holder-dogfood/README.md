# Holder dogfood: a holder's outputs and what a held Program publishes, on paper

The paper dogfood of [the holder outputs draft](../../project/2026-11-29-holder-outputs-draft.md) (leaf `ExXYO7`, criterion `4X3`). A blind `claude -p` agent gets the kit's documentation as it is, three drafts' API sections (the recursive shape, Programs and handles as arguments, and the holder outputs draft: `each` and `to` port families, `.wireEach`, `declared` outputs, `ctx.programs` with no `record`), a task and rules, and writes a Dialect, a Grammar, part of a runtime and three files it cannot run. Nothing is built, so there is no checker: the hand-ins are read by hand. The findings are in [project/2026-11-29-holder-dogfood-findings.md](../../project/2026-11-29-holder-dogfood-findings.md).

The questions: does a language whose ports depend on its Program declare them with `each` or `to`, or fall back to fixed ports, names in text or a record; does the one file that makes Programs run together say `.wireEach` or each wire; where does a check read a fact about another Program; and does the author stay in control of what is delivered?

```
scripts/holder-dogfood/run.sh <fresh absolute dir outside the repo> <orbits2 | sheet2 | bench2> <sonnet | haiku>
scripts/holder-dogfood/cut.sh
```

`run.sh` runs [the shape dogfood's launcher](../shape-dogfood/run.sh) with `PACKET` set to this folder. The launcher runs `claude -p`, so it needs the Bash sandbox off. `cut.sh` rewrites `draft-api.md` from the three drafts in `project/`.

| Path | What |
|---|---|
| `draft-api.md` | the three drafts' API sections as one page. Written by `cut.sh`: each draft's "The draft API" section from its heading to "What to report", without the italic lead-in. The stage 2 section also stops before "A call for a named shape", because the call form is parked (Ben, 2026-11-29). **The file here is the cut of 2026-11-29, session 18**, made after both drafts were revised from the legs' findings and Ben's rulings: it is the API the build is detailed from. The cut the six legs got is this file at commit `f50b49d` (`git show f50b49d:scripts/holder-dogfood/draft-api.md`), and each leg's `brief.txt` names what it was given |
| `cut.sh` | the cut. Its opening text (the title and what the three parts are) is this packet's own. Until session 18 it also carried three things settled after the stage 2 section was written (`program("<ns>", { dialect })`, a port as data, what a slot's check sees); the stage 2 section now says them itself |
| `tasks/orbits2.md` | circles whose markers play two held instruments of different languages, and the one file that makes them heard (a Sequencer: not a workbench) |
| `tasks/sheet2.md` | a printed sheet set in held typefaces, where a check needs a face's weights and the runtime needs its measurements, and the one file that shows a page (Page Layout: not a workbench). The leg also writes the lines the typeface language's author adds to her Dialect |
| `tasks/bench2.md` | the workbench-language side: a language that holds a sequencer-like Program and its instruments, and delivers what the sequencer says it sends |
| `rules.md`, `brief.md` | the hand-in, the report's eight sections, the brief |
| `runs/<date>-<task>-<model>/` | each leg's hand-in, `REPLY.md`, `metrics.json`, `brief.txt`, the transcript. Never edited after it lands. No hand-in was massaged: the findings count what each would have needed |

## The built-kit legs (`built/`)

Leaf `6fLk0v`: the same three needs, run on the built kit, where a leg can run what it wrote. **No leg has run yet.**

```sh
scripts/holder-dogfood/built/run.sh "$(mktemp -d)/leg" <orbits | sheet | bench> <sonnet | haiku>   # sandbox off
```

`run.sh` sets up `<dir>` (task, rules, given packages, `check.sh`, `hash.sh`, and under `docs/kit/` START.md, API.md, glossary.md, `docs/` and the define, compose, package, run, seam and view READMEs), runs `claude -p` there, and records the leg under `runs/<date>-built-<task>-<model>/` with `check.txt`, `log.jsonl` (each check the leg ran), `metrics.json` (`outside`: every path outside its folder it touched) and the transcript. `HOLDER_SETUP_ONLY=1` stops after the setup; after a leg run by hand, `node built/record.js <dir> <task> <model>`.

| Task | The leg writes | Given | Workbench? |
|---|---|---|---|
| `orbits` | a package that plays held instruments, and three composing files | `tone`, `drums` | no |
| `sheet` | a package set in held typefaces, and three composing files; may add to `face` | `face` | no |
| `bench` | three composing files only | `tone`, `drums`, `loops` | yes |

`check.sh` runs `check.js`: given packages unchanged (`face` may change; its lines are listed), every package through `scripts/pkg-trial`'s checker, each of `play1.js` to `play3.js` through `wb run` with every diagnostic as code, part, member and message, and `REPORT.md`'s headings. `./check.sh <file>.js` plays one file. Warnings do not fail it. **It does not judge what a file does**: whether the deliveries are the task's is read by hand.

**Isolation.** `check.sh` runs from `<dir>.kit`, a copy of the kit and the checkers made at setup, with no test, example, project document, task or other task's package in it. The leg is told not to read it; nothing stops it, nor a `ls` of `<dir>`'s parent, so give each leg a parent of its own and read `metrics.json`'s `outside`. Links in the copied pages into `project/` are dead.

`bench` replaces `bench2`: a language that delivers what a held Program sends cannot be built yet (holding is not composing, and the workbench Dialect is stage 3), so the leg writes the composing files that kit/compose offers instead.

The packages under `built/packages/` are fixtures (rehash with `node scripts/pkg/hash.js <folder>`); a leg's copy of `loops` shows how a `to` family is declared, so only `bench` is given it.

## What could tilt it

- **The draft's snippets show `each`, `to`, `.wireEach` and `declared`** in placeholders, and fixed ports have no snippet in the draft. A leg that copies writes the draft's way. The rules name fixed ports and text as allowed choices to balance this; they cannot remove it.
- **The tasks describe the need, and the need was chosen to fit the draft.** "Nothing limits how many" instruments or faces rules out a fixed number of ports before the leg chooses. The sheet task says outright that the weights are needed "when the file is checked" and the measurements "while it runs", which is the draft's own split.
- **The bench task tells the leg what the sequencer-like language's outputs are** ("one for each different input its marks name"), since that language is given. So the bench legs test the consumer of a `to` family, not whether a leg would invent one.
- **The other languages are a few lines in the task, not packages.** A leg cannot open a held package's generated reference.
- **Nothing runs.** A leg cannot find out that what it wrote would be refused.
- **`kit/compose/README.md` is not in what a leg gets** (the launcher copies `kit/START.md`, `kit/API.md`, `kit/define/README.md` and `kit/docs/`, as for the earlier dogfoods). `kit/API.md` links it for wires. A leg that asks for it has found a gap in the packet, not in the draft.
- **Part 2's text contradicted part 3 for the six legs** on `record` and on a port's form, and the opening said which wins. Both sections were revised in session 18 and agree now.
