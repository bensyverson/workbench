# scripts/request-suite: a fixed list of requests for the in-page agent

A person types a request into a workbench page and [kit/agent](../../kit/agent/README.md) changes the workbench. This suite is a repeatable list of such requests, each with a predicate over what the agent leaves, so a regression or a gap shows up before a person meets it. It makes no model calls: an integrator dispatches blind agents with the prompt and the eval tool of [scripts/slice-trial](../slice-trial/README.md), then `score` reads what they left.

## Usage

Run from the repo root.

```sh
node scripts/request-suite/run.js                                      # the primer
node scripts/request-suite/run.js list                                 # id, kind, workbench of each request
node scripts/request-suite/run.js plan [--only <id>] [--results <folder>] [--json]
node scripts/request-suite/run.js score <results folder> [--only <id>] [--json]
```

`plan` prints, for each request, the commands of its blind leg: `mkdir` for the session folder, `slice-trial/build.js` for the prompt file, the `slice-trial/eval.js` line (the leg fills in its code file) and the `answer.md` the leg writes its last message to. `--results` is where the session folders go; the default is a folder under the temp directory. Dispatch one agent per request, giving it its prompt file, the eval line and the answer path, and nothing else. Then:

```
$ node scripts/request-suite/run.js score <results folder>
request                 builds  predicate  evals  expectFail  result
survey-reach            yes     pass       3      -           ok
survey-distance-points  yes     FAIL       5      matched     ok
…
13 requests: 13 scored, 0 missing; builds 13; predicate pass 11; expectFail matched 1 of 1; 0 regressions, 0 unexpected passes
```

`builds` is the final text passing `wb check` and `wb show` (kit/wb). `predicate` is the request's function in `checks.js`. `evals` counts `steps.jsonl` lines. `expectFail` is `matched` when a request marked as failing today failed, and `UNEXPECTED PASS` when it passed: that is good news that needs `expectFail` removed from `requests.json`. `result` is `ok` when the row is what the suite expects, else `REGRESSION` or `MISSING` (no session folder). A `why` block under the table gives each failing row's reason.

Exit codes: 0 every row as expected; 1 a regression, an unexpected pass or a missing leg; 2 bad invocation; 4 a file could not be read (the results folder, a workbench, a predicate missing).

## Files

| File | Holds |
|---|---|
| `requests.json` | each request: `id`, `kind`, `workbench` (a `gallery.json` name or a `path`), the `request` text, `expectFail` (`code`, `reason`) |
| `checks.js` | one predicate per request, `checks[id](ctx)` answers `true` or a sentence; `ctx` has `before`, `after`, `answer`, `steps`, `check`, `show`, `run` (types: `lib/types.d.ts`) |
| `run.js` | argv, printing and exit codes |
| `lib/requests.js` | loads requests, resolves gallery names and workbench files |
| `lib/plan.js`, `lib/score.js`, `lib/table.js` | the plan's commands; a leg's row and the summary; the table |
| `lib/probe.js` | opens a leg's text in a Core and asks it as the page's eval tool does |

A leg's session folder is `<results>/<id>/`: `workbench.js` and `steps.jsonl` are what `eval.js` writes, `answer.md` the leg's last message. A leg that never called eval has no `workbench.js`; its text stands as the request found it. `answer.md` matters for requests whose right outcome is a reply (`survey-unsatisfiable`, `survey-vague`).

## Adding a request

Add the entry to `requests.json` and a predicate of the same name in `checks.js`, written from the request's words, not from a reference answer; a test refuses a request without one and a predicate without a request. Predicates on gallery workbenches should lean on params and shows, not on the file's exact text: others edit those files. Mark `expectFail` only for a gap you can name by diagnostic code.

## Traps

- **A gallery workbench is edited by others** → a predicate that reads one file's text (`playground-layout`, `lens-second-lens`) may fail for the file, not the agent; read the leg's `workbench.js` before blaming it. (confirmed 2026-12-02)
- **`wb.run` plays with no keys pressed** → a predicate cannot see a rover drive; make the request one a start state answers (`survey-start-on-sample`). (confirmed 2026-12-02)
- **The probe hands its data out through `globalThis.__requestSuiteProbe`** because a tool result is cut at 16 KB and a run's state is longer; a kit change to eval's scope that stops code reaching `globalThis` breaks `lib/probe.js`. (confirmed 2026-12-02)
- **`score` of a gallery workbench plays every package example** → `fm-voices-rate` takes about 5 s to check; the other rows take well under a second. (confirmed 2026-12-02)
