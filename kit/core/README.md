# kit/core: what a workbench keeps, running or not

The part of [the core design](../../project/2026-11-30-core-design.md) that is built: the diagnostics list. No DOM and no Node built-ins, so a page, a tool and a test use the same one. Its first user is [the workbench page](../page/host/README.md)'s diagnostics panel. Tests: `test/diagnostics.test.js`.

## API (`diagnostics.js`, types in `types.d.ts`)

| | |
|---|---|
| `listedDiagnostic(source, d)` | any of the kit's diagnostics as a `ListedDiagnostic`: `source`, `code`, `severity`, `message`, `fix?`, `file?`, `line?` (from `loc` or `line`), `text` (`d.text`, or the code, the message and the fix) |
| `createDiagnostics()` | one list, its own slots and subscribers |
| `.report(list)` | appends to the `host` slot |
| `.replace(slot, list)` | replaces one of the other slots |
| `.list()` | a new array: the slots one after another, in `SLOTS`' order |
| `.subscribe(listener)` | `listener(list)` is told by `notify`; returns the unsubscribe |
| `.notify()` | tells every subscriber if the list differs from the one last told |
| `runDiagnostics(status)` | a run status (`page.status()`) as `{ halted, page, run }`; `undefined` empties all three |
| `testDiagnostics(packages)` | the package tests' results as the `tests` slot |

The slots, in order:

| Slot | Is | Written |
|---|---|---|
| `host` | problems the host or a tool reported, refusals included | appended to, never emptied |
| `tests` | the package tests' | by each test run; emptied by another workbench |
| `load` | the load's, with the render check's | by each load or installed text |
| `halted` | why the frame loop stopped | each look at the run |
| `page` | the page's | each look |
| `run` | the run's (a rewind shortens it) | each look |

## Invariants

- Writing a slot tells nobody. A writer writes all it has, then calls `notify` once, so a subscriber never sees half of a change.
- The first `notify` always tells, an empty list included. After that "differs" means the entries' `text`, in order: a change of only a severity, a source or a line is not told.
- A slot holds the entries it was given when it was written. A source whose own list changes later is listed again only after another `replace`.
- A slot is not a `source`. A refused edit is a `run` entry kept in the `host` slot, and a halt is a `page` entry in the `halted` slot.
- Nothing here groups, sorts or removes duplicates: that is the viewer's. A halt is listed twice, as `halted` and as the page's own H004.

## Diagnostic codes

None of its own: it lists other modules'.

## Traps

None yet.
