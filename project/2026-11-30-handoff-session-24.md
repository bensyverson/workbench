# Handoff: both rulings are built, and Apply carries only the params a person set

*2026-11-30, session 24 (main thread; implementers and reviewers all Sonnet, at Ben's word). Picks up after [the previous handoff](2026-11-30-handoff-stage-3-closed.md). This session's commits are `3c01edd..9a3aaf5`, plus this file's.*

## Needs Ben's eyes

1. **Stage 5** (`a8HRUF`) waits on Ben's ruling on the two questions in [the direction doc](2026-11-29-workbench-in-workbench-direction.md) ("Open with Ben" 2 and 3). The integrator's recommendation is recorded there: preview a design by switching the page to it, no live nesting; tools draw their own interface as web code.
2. **A built fix was not merged:** the handle-test scan (S301) refusing a lambda's own field such as `s.view.<field>`. The error now says to rename the field. The precise fix is on branch `parked/s301-lambda-scan`; why not is in [the backlog](backlog.md).

## What landed

- **An example with a required input plays alone** with a warning, reading the type's zero (a record field's declared default where it has one). A type with no zero, and every workbench file, still refuse. **A Program with an unusable name** plays under a safe part name, H017 suggesting the rename (`119da89`, `0dbadfc`).
- Manifest tests name family members; presets that hold Programs get the S301 scan.
- Fewer second diagnostics; `glue` is now `file`; `wb show` lists frames, edges and where views land; `wb help workbench` (`b1db4cc`).
- A silent dropped wire after an early `.check()` (`5e8684c`).
- **Apply:** a text that cannot run clears the page; the build of an edited text is handed only the values the run holds as set (`run.setParams`), and the rebuild input's `unset` names the rest (`786b271` to `9a3aaf5`). It took four rounds: each review found a lost value, and the last replaced guessing from declarations with asking the run.

Decisions the integrator made, each open to overruling:

- An unfed required input reads zero, not null (null suits if runtimes must handle absence).
- `wb check` exits 0 on warnings; the docs were corrected to say so.
- On Apply, a declared value the text changes wins over a set one. A param that only another param's value adds keeps its set value even then.
- When a Program refuses the kept values together, Apply starts a new run and says why (passed over: installing with every value dropped, which keeps the run's history).

## Review

All kit code had an independent Sonnet review. Not reviewed beyond the integrator's read: the review fixes `5e8684c`, `6dc37ad`, `fc6be8e`.

## Next

- `job orient` points at `a8HRUF`, which needs item 1.
- `kzjN2Q` (a render view's checked drag) is ready: a draft, then blind legs.
- Open issues from this session: `Ld3Wck` (two ways Apply still drops interdependent values), `TGDSXf` (a conditional param cannot be switched off again; older), `c07PHT`, `uZn7hb`, `HOkpOT`, `yH75P6`, `6SktgL`, `LsnVKB`, `GdRqyv`, `VKvMd1`. The CPU tier decision `wCaxl0` stays parked.

## Prerelease and suite

At `9a3aaf5`: `npm run test:prerelease` 46 pass of 46, 72 s; `npm test` 4,430 pass, 0 fail, 29 skipped, 14 s.

## Loose ends

- One worktree remains, `.claude/worktrees/agent-a65a42dd9c4518c14`: the session's shell was inside it, so it was not removed. Its work is on `parked/s301-lambda-scan`; remove it with `git worktree remove --force` and delete branch `worktree-agent-a65a42dd9c4518c14`.
- The browser checks of the Apply path were headless WebKit; Safari proper, touch and uploads are still unchecked.
- The session's commits are pushed.
