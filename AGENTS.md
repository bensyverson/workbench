IMPORTANT: As you implement features, keep the documentation in `project/` and `scripts/*/README.md` up to date; update README.md only when a doc file is added or new users must know.

## Overview

The Workbench Kit prototype. A workbench is a domain language plus an IDE, an agent and a book, running as one page in the browser, including inside a Claude artifact. The kit is written once, in Rust: a parser, checker and interpreters for Bench (the language a workbench is written in), a typed IR, wasm and GPU backends, the run and the page's core; `wb` is the command line over it. The page is a thin layer of JavaScript in `web/`. The JavaScript kit that came first retired on 2026-12-09 (last commit holding `kit/`: `f17fc1ef`; [the map](project/2026-12-09-js-kit-retirement-map.md)).

**Stack:** Rust (a Cargo workspace: `Cargo.toml`, `crates/`, toolchain pinned in `rust-toolchain.toml`; [the migration plan](project/2026-12-04-rust-core-migration-plan.md)) and Bench (`bench/`: the language's specs, the kit's own packages, the glossary). No JavaScript lives outside `web/` (the page), `scripts/` (tools and trials) and the crates' wasm tests (`crates/*/tests`, node tests over the compiled core). That JavaScript is plain ES modules, type-checked by TypeScript (`checkJs`, `strict`; `npm run typecheck` covers `web/` and `scripts/`), shared types in `.d.ts` files, tested with `node:test` on Node 26; there is no build step. `npm install` sets up the pre-commit hook, which runs `npm run typecheck`, `npm test` (the web, scripts and crates wasm tests; about 14 s: `npm test` 13.5 s wall, 2026-12-09, its slowest file `scripts/release-wb` at about 9 s of tests) and then the Rust gate: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, the workspace's test binaries (`cargo test --workspace --lib --bins --tests`'s, run all at once by `scripts/rust-tests/`, then the tests named `timed_*` one binary at a time: **a test that asserts on wall time is named `timed_<name>`**; 36 to 37 s on the M5 Pro with other agents' work on it, 2026-12-15, so over the 30 s warning, bound by about 480 s of test CPU on 18 cores (about 27 s at best), of it about 120 s wb-core's integration tests, 105 s bench-export's and 100 s wb-cli's, mostly evaluation and C builds run under sanitizers; `scripts/rust-tests/README.md` has the commands; the doctests, four README examples at about a second of rustc each, run in the prerelease suite as `cargo test --workspace --doc`; `RUSTC_BOOTSTRAP=1 cargo test --workspace --no-fail-fast -- -Z unstable-options --report-time` prints each test's time, which `-q` hides; Rust integration tests are one binary per crate, `tests/it/main.rs`: add a file there with `mod <file>;`, and keep one out only when it needs its own process, as a `#[global_allocator]` does) and a wasm build of the libraries. Each test run has a 30 s budget: the hook warns when a run goes over it (`scripts/suite-times/` finds the slow JS files; build time is reported apart for Rust). Slow tests (long seeded runs, sweeps over every preset) go in a `prerelease/` folder beside `test/`, named `*.prerelease.js`, or are `#[ignore = "prerelease"]` in Rust; `npm test` and `cargo test` skip them and `npm run test:prerelease` runs them (the JS files, the Rust tests ignored as `"prerelease"` and the doctests, all at once, [`scripts/prerelease/`](scripts/prerelease/README.md); a test ignored for any other reason, such as a red probe filed for a finding, is not run, so a red suite is a regression). **A sweep is its extremes plus a seeded random sample of the middle** (`wb-sweep`: `WB_SEED=<n>` replays a failure); `npm run test:release` runs every sweep in full. The main thread runs `npm run test:prerelease` once per session, at wrap-up before the handoff, and records a failure in the handoff; `npm run test:release` is for a release. **Subagents never run the full prerelease suite**: `npm test`, `npm run typecheck` and the Rust gate are their gate. A subagent may run a single `*.prerelease.js` file its change touches, or one its brief names. Sandboxed sessions: `git` and `npm` need the sandbox off for their home-directory files (see `project/agents/harness.md`). The goldens under `crates/*/tests/golden/` are frozen fixtures of the retired JS references: a change to one is by hand, with a written reason. `scripts/parity/` keeps the two generators that still exist (`math-goldens.mjs` and `panel-tables.mjs`).

Review baseline: 2026-11-23T15:00:00-06:00

## What to read, when

| Situation | Read |
|---|---|
| New to the kit, installing it or running the Quick Start | [README.md](README.md) |
| Before relying on a past plan, finding or ruling | [project/](project/): dated documents; the binding rulings are in [delivery decisions](project/2026-11-23-delivery-decisions.md). Live plans are in `job` |
| When a Bench or workbench term is unclear (terms are capitalized) | [bench/GLOSSARY.md](bench/GLOSSARY.md) |
| Before building a workbench in Bench, or changing what such an agent reads | [guide/README.md](guide/README.md) (for whoever edits the guide) and [guide/SETUP.md](guide/SETUP.md) (what the agent reads) |
| Before changing Bench itself, or its kit packages | [bench/README.md](bench/README.md): the language, modules, views, workbench-file and book specs, and `bench/packages/` |
| Before changing or calling a crate | `crates/<crate>/README.md`: its API, invariants, diagnostic codes and Traps |
| Before running or changing an analysis or trial tool | `scripts/<tool>/README.md`: its usage, records and Traps |
| Before working in a worktree, or integrating a subagent's branch | [project/README.md](project/README.md): its Traps |

## Local rulings

**Dogfood our own designs before locking them in.** Whenever we ask an agent to use something we made (a DSL, an API, a tool, a document set), have a few fresh agents use it and report on the experience before the design is frozen and fully implemented: how hard the task was, where the rules or documents misled them, what they had to guess. Give them a strict rule set (checkable by a program where possible) and the draft API, then review their output by hand. Their difficulty is feedback on the design, not on the agent: change the design, then rerun. Massaging their output to make it compliant is fine, and the size of the massage is itself a finding. This adds to the shared rules and overrides none; why: [the M3 plan](project/2026-11-24-m3-kit-v0-plan.md) (Ben, 2026-11-24). Our process, how to read what comes back (a leg's guess is friction in our context, not a spec; diverge before converging) and the cadence (gang changes into one combined run): [project/dogfooding.md](project/dogfooding.md) (Ben, 2026-12-02).

**Serve more than the founding examples.** The core and Bench hardcode no workbench's vocabulary (a control set, a frame size, a HUD): a workbench declares it. Every contract names a workbench it must serve other than the founding ones (DMG, fields, data), and each brief says which; a review checks the change against it, not only against the brief; each design stage's dogfood includes a non-game leg. Never write a founding example's set into a brief as a floor ("at least DMG's …"): an agent builds the floor as the whole. This adds to the shared rules and overrides none; why: [the overfit finding](project/2026-11-27-founding-example-overfit.md) (Ben, 2026-11-27).

**Dual-review consequential changes (trial).** A change that is hard to reverse, silently wrong when wrong, or built on by much else (a wire or record format, a public API, concurrency or time, a platform, security, data loss) gets two independent reviews: a Sonnet and a Qwen at high thinking, on one brief with a "what must never happen" list and a failing probe first. One fixer takes the union, each item tagged by finder; the ledger notes record each reviewer's unique finds and misses. It adds to `project/agents/review.md` and overrides none. Why: the macOS platform's two reviews overlapped on four findings and each caught HIGH defects the other missed (Ben, 2026-12-15).

**Qwen runs go through the ledger.** Launch every pi run with `/Users/ben/git/localmodels/scripts/pi-run.sh` (as the Bash tool's own `run_in_background` command), which writes the run's row as `pending`; once the diff is integrated, `pi-ledger.py judge` it from the diff, not the run's report; `pi-ledger.py pending` must print nothing before a handoff. Why: runs were scattered across handoffs and their logs lost (Ben, 2026-12-15; [the ledger](../localmodels/ledger/README.md)).

**No lasting JavaScript escape hatch.** Package code must lower to any backend (C, wasm, GPU): it is Bench or another checked language, never runtime JavaScript. Don't add a new way for a package to run unlowered code. The one allowed use is UI: a package *may* draw a custom element in JS, but that is never the default; use the kit's own UI language wherever it can serve, and call out every exception clearly and loudly. A renderer is computation, not view code: it may not be JS. **Host plumbing is not an escape hatch:** the JS a web host needs to function (a texture upload, a file pick, an audio device) belongs to the host, stays thin and holds no application decision; what the ruling bars is application-level functionality in JS that Bench could express and every backend could lower (Ben, 2026-12-16). Why: agents take an escape hatch every time, and then the kit is only a complicated web app builder (Ben, 2026-12-03; [the pressure test plan](project/2026-12-03-bench-port-pressure-test-plan.md)).

<!-- agents:begin core@2a7a02 -->
## Working rules

**Understand the why.** Work out the goal behind a request before solving it, from the docs and the context — beware the XY problem.

**Diverge, then converge.** First brainstorm options (create choices), weigh them against the user's goals, recommend one (make choices), then execute it. *A session* says when to stop for the user instead.

**Ambiguity.** If the *code* could go several ways, choose the idiomatic one for the language. If the *requirement* could, choose the reading that best serves the user's goal, and record it as a decision.

**Dependencies.** Avoid them unless re-implementing would be unreasonable; ask before adding one; each is security and maintenance surface.

**TDD, strictly red/green.** Write tests for every case and every new method first, watch them *all* fail, then implement. A test that is green during red tests nothing — remove or rewrite it. If an existing test must change to pass because the behavior or expectation has changed, explain why clearly. Every bug fix starts with a regression test.

**Plans and tasks live in `job`.** Open a work session with `job orient` (no arguments). Don't use Plan Mode or ad-hoc todo lists.

**Read by situation, not by habit.** The head of `AGENTS.md` has a *What to read, when* table: each row names a situation and the doc it calls for. Read a doc when its row applies.

**Don't tour the codebase.** Start from the README and the docs (an Explore agent is fine); dig only where the task leads — once you have a specific need, read as much as that need requires.

**Scripts.** Analysis tooling goes in `scripts/` so it can be re-run — check there before writing one.

**Shell variables.** Never store a command or a list of arguments in a plain shell variable. zsh doesn't split `$VAR` into words, so `git commit -- $FILES` passes one path made of every name. Use a function or an array, or write it out. This applies on remote machines too.

**Critique before declaring done.** Re-read the original request: is the need actually met? Do lint and tests pass? Are docs updated? What would an expert flag? Fix serious flaws before reporting.

**Tidiness.** No stray files in the repo root; delete transients, and file valuable artifacts (reports, scripts) where they belong.

**Documentation.** Keep the project docs current as you build. Touch the README only when a doc file is added or new users must know.

**Traps.** A project quirk that cost you time goes in a `## Traps` section of the README in the folder it's about, as one line of about 30 words: `- **<symptom>** → <what to do>. (confirmed YYYY-MM-DD)`. Anything longer is a bug to fix or a doc to write. When you hit a documented trap, delete it if it no longer happens, or update its date if it does.

**Where these rules come from.** The marked regions are generated and shared across repos via a CLI tool named `agents`; don't edit inside them. If a rule here is wrong, misled you or cost you time, say so in `project/gotchas.md` prefixed `rule:`; that is how shared rules get reviewed.

**Local rulings.** A repo-local ruling, or an override of a shared rule, lives in the project-owned head of `AGENTS.md`, above the generated regions. Keep these extremely concise and directive.

**American English.** Write American English everywhere; code, comments, docs, commit messages, memories: color, behavior, center, -ize, labeled, gray, catalog. Keep an external API's own spelling as-is (e.g. Apple's `isCancelled`).

## A session

- **Start from the handoff doc in `project/`, if the last session left one, and `job orient`.** A handoff is current only if nothing has been committed since it (`git log` after its date); an older one is history, not a starting point. A handoff the user pastes wins.
- **On the main thread, read `project/agents/delegation.md` in full before you begin, so whether to delegate is a choice, not a default.** A subagent skips this: its brief is its scope, and it doesn’t delegate further.
- **Work as if the user isn't around, even when they're replying.** At each decision, find the options, recommend one and go ahead with it. The user is *on* the loop, reading your reports, not *in* it. Stop for them only at a major fork: a philosophical or taste question about the system's design. At the end, report each decision you made, with the options you passed over and when the user would pick one of them instead.
- **Before starting, say what needs the user's eyes.**
- **Get independent review of the code you land**, at the triggers in `project/agents/review.md`, and before handoff.
- **Keep working while there's work; once past your context line, start nothing new.** The main thread's line is 33%, a subagent's 40% (read with contextfill; never estimate). Those are defaults: when the contextfill hook names a line, its line wins. The line is where wrapping up begins: finishing what's in flight and handing off happen after it, however far past it that takes. It is not a cutoff, so until you reach it, keep taking on work; don't start wrapping up early. A delegating main thread: delegation.md ▸ Carving the work.

## Git

- Offer to commit when a unit of work is complete and accepted. Rebase onto upstream; ask on real conflicts, explaining the conflict in plain terms first.
- Commit all uncommitted files together — later changes usually depend on earlier ones, and a half-working state helps nobody. Never amend.
- The subject completes "This commit…": present-tense verb first — "Adds…", "Fixes…", "Retires…". Detail goes in the body.
- Pass the message with `-F <file>`, not inline `-m`; the shell interprets `-m` first. Same for `job`: `note`, `done`, `add` and `edit` all take `-F <file>` (`-F -` reads stdin).
- Pre-commit hooks run the formatter and tests. Run them yourself first (see the stack rules).
- Never pipe a gating command (`git commit … | tail`) — the pipe swallows its exit status, so a following `&&` runs even after a failure.
- Before pushing a repo you haven't been working in, check what's ahead of upstream (`git log @{u}..`). Push only commits you made, or ask.
<!-- agents:end core -->

<!-- agents:begin principles@7a5b19 -->
## Principles

Defaults, not laws. When we break one, we do it consciously and say so in the report and the docs.

- **Pragmatism.** Builders, not purists. Practical choices that serve the near-term goal and protect the long-term one.
- **Eat the frog.** No band-aids. Given an easy-but-compromised path and a correct one, take the correct one; fix problems at the source. Keep YAGNI in mind, but when a need is obvious, don't underdeliver.
- **Composability.** Simple, strong components composed into systems — never a monolith.
- **Library + thin executable.** Core logic in a library; the app or CLI is a light consumer, so the core can be reused elsewhere. An adapter that holds a decision rather than wiring one is a bug.
- **Decoupling.** Tight coupling makes testing, debugging and refactoring hard — separate concerns. Separating a model, its storage and its UI is the everyday case: databases and UI frameworks change; today's web app may grow a CLI or mobile app.
- **Just enough abstraction.** One layer around an LLM provider is prudent; a `TextGenerationProvider` above it is not.
- **Readable file sizes.** Aim for files a reader can hold in their head (a few hundred lines; ~400 is the comfortable ceiling). Past ~2k lines, navigation degrades and errors accumulate; splitting also makes functionality discoverable by filename.
- **Comments say why, not what.** Doc comments state *what* concisely; other comments only explain the non-obvious. No change history in comments. Most code needs none.
- **Strongly typed.** Prefer enums, named constants and config over magic strings and numbers; prefer typed structs over dictionaries, even for wire types. Two packages exchanging data across a serialization seam share **one** struct that both import, never a hand-written twin on each side — the type checker cannot see across encode/decode, and two definitions drift. Given a bool and a typed constant, take the typed constant: a bool named for one consequence gets reused to gate the others until it means several things, so name the underlying *fact* as a type and let the behaviors follow.
- **Previews.** Give each UI component a way to render in its various states — a SwiftUI `#Preview`, a demo page, a story — the foundation for tests and for human review.
- **Async by default.** Keep the app interactive during heavy work; surface loading and error states. On the web, prefer progressive enhancement over full reloads.
- **Event streams where they fit.** Append-only logs are auditable, undoable, and time-travelable.
<!-- agents:end principles -->

<!-- agents:begin docs@5a5b31 -->
## Documentation practice

- **Plans, findings, designs and decisions go in `project/` as dated documents** (`YYYY-MM-DD-title.md`) — the written history of the project. They are point-in-time records: correct an earlier one *in place*, as a marked block quote, rather than silently editing a number or leaving a stale claim standing. Do not add them to the doc list in AGENTS.md.
- **Every figure names the tool and flags that reproduce it.**
- **Work decided against goes in `project/backlog.md`**, not into silence: one dated H2 per item — what it is, why it's parked, and *what would un-park it*. Nothing there is scheduled or blocking; active work lives in `job`. Check it before proposing something that sounds novel.
- **When a finding overturns a premise, edit the premise.** Readers act on the title and opening; a correction appended underneath doesn't reach them.
- **A wrong documented cause is worse than none** — it stops the next reader looking. Correcting one means saying it was wrong, not quietly rewording.
- **Open the note before you cite it**, and check whether a recorded ruling has been superseded before passing it on.
- **Every repo has a README; if none exists, write one (delegate it if you can).** It is tight: the project's name and a one-line description a non-technical reader understands (6th-grade reading level); one short paragraph of what it is; how to install or consume it; a crisp Quick Start with an example or two; links out to the specific docs for anything more; authorship and license at the end.
- **The head of `AGENTS.md` says where the documentation lives, in its *What to read, when* table; keep the table current with formal documentation, but exclude project/ docs such as plans and research.** AGENTS.md is read by every agent, even subagents, so keep it focused and intentional.
<!-- agents:end docs -->

<!-- agents:begin index@9d0463 -->
## Situational instructions

These files carry instructions for specific situations. When one applies, read the file before acting and follow it.

| Situation | File |
|---|---|
| Before measuring anything, verifying a claim, or writing down a cause | `project/agents/evidence.md` |
| Before filing or claiming work in job, and when running as a subagent | `project/agents/jobs.md` |
| Before writing a plan, importing a `tasks:` block, or detailing the leaves of work ahead | `project/agents/planning.md` |
| Before dispatching any subagent | `project/agents/delegation.md` |
| The first time a tool call is refused or denied, and before briefing a subagent | `project/agents/harness.md` |
| Before handoff, when a job container closes, and before building on unreviewed code | `project/agents/review.md` |
| When running as a subagent, before your first tool call | `project/agents/subagent.md` |
| Before building or extending a command-line tool | `project/agents/cli-design.md` |
<!-- agents:end index -->
