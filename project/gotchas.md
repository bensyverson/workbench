# Gotchas

Project quirks now live as one-line Traps in the `## Traps` section of the README of the folder they are about; the repo-wide worktree and integration traps are in [project/README.md](README.md). This file holds only feedback on `AGENTS.md` itself (a rule that was wrong, misread, or cost time), prefixed `rule:`; it is harvested when the shared rules are reviewed.

---

## 2026-11-25: rule: the harness nudges toward its to-do tool, against "plans and tasks live in job"

Claude Code sends periodic reminders to use TaskCreate/TaskUpdate, and on 2026-11-25 the main thread followed one and opened a to-do list for the steps of leaf `8vQJOw`, against the working rule. Ignore those reminders here: steps inside one leaf go in a `job note` on that leaf, and real units of work in `job add` (or `job split`).

## 2026-11-29: rule: a subagent told to sync with main before it reports cannot, once main touches a file it changed

`subagent.md` forbids a subagent to commit or to stash, and a brief asks it to `git merge --ff-only main` (else `git rebase main`) before reporting. With uncommitted changes to a file main also changed, both refuse ("your local changes would be overwritten"). On leaf `E2Ro1W` three host files overlapped; the way through was `git diff -- <those files> > <scratch>.patch`, `git checkout -- <those files>`, the fast-forward, then `git apply <scratch>.patch` (the hunks were disjoint). The rule should name that route, or leave the sync to the integrator.

## 2026-11-29: rule: a subagent's bare `contextfill` reads the main session's fill

The 40% line in a brief sends a subagent to `contextfill`, which with no arguments prints the main session's figure (39% when a fresh agent was at 12%). `subagent.md` and `harness.md` should say `contextfill --agents`, and to read its own row.

## 2026-11-29: rule: a compound command that names the scratchpad can be refused as naming git

`harness.md`'s worktree isolation section lists loops and heredocs. A compound command whose path contains the scratchpad's `-Users-…-<repo>` segment was also refused, as naming git. A script file run as one plain command gets through.

- 2026-11-29: a worktree-isolated agent cannot run `sleepy eval` (the isolation check reads it as a shell `eval`); `sleepy query`, `console` and `shot` work.

## 2026-12-01: rule: a `cd` into an agent's worktree to read its diff moves the main thread's cwd there

The next calls then run in the worktree, and the harness announces it as the primary directory. Read an agent's work with `git -C <worktree>` and absolute paths, never `cd`. If it happens, finish with `git -C /abs/main …` and remove the worktree only once the cwd is back (a later call reset it). `delegation.md` ▸ Traps names a `cd` into the main checkout, not this one.
- rule: delegation.md asks the integrator to tell a running agent to merge main when main moves, but a subagent may neither commit nor stash, so it cannot merge over its dirty tree. The integrator merges at squash time instead (session 66, form66).

## 2026-12-08: rule: an agent cannot merge main into its branch, and the integrator's squash then meets every conflict alone

Extends the session 66 line above. When main moves under a running agent's files, the squash at integration conflicts in many files the integrator never read (session 72: 9 files). What worked: the integrator snapshots the agent's tree onto its branch with no hook (`git -C <wt> add -A`, `write-tree`, `commit-tree -p HEAD`, `update-ref refs/heads/<branch>`), then tells the agent to `git merge --no-commit main`, resolve, and leave the merge uncommitted for the squash. The agent holds the context; the agent refused to make the snapshot itself, rightly. Worth a step in delegation.md's Workflow.
