# One lab for every agent: a draft API and CLI

*Draft, 2026-11-29, at `a006144`. Nothing here is built or ruled.*

Ben, 2026-11-29: "I think we need a script/API for browser-bound agents, and a CLI for terminal agents, to interact with, compose, debug, and run workbenches. We could even incorporate `sleepy` for them to check custom UI work (optional, for macOS-based terminal agents)". He had asked whether an agent can see a run's refusal (N002, N018) without a browser.

**Goal.** An agent building a workbench finds out what is wrong, and why, from the kit itself, not from a person or a trial's private script.

**Recommendation.** One Node-free library, `kit/lab/`, over modules that already run without a DOM, with two thin faces: a command, `wb`, and a page global. Build `wb run` first.

## 1. Today

The [proposal](2026-11-23-workbench-kit-proposal.md) (§1, §9, §11) gives the UI, the agent and the book one lab API and one address scheme. Little of that was built under those names:

| Promised | Today |
|---|---|
| `Workbench().lab({ probe })`, `Skin` (§9.1, §9.2) | Not built; `kit/compose`'s glue and `defineUI` took their place |
| `lab:` addresses, `reveal`, the book (§9.3, §10) | Not built. The kit's own addresses: `<part>.<port>`, `<part>.view.<view>`, `param.<name>`, kernel ids `<instance>.<slot>` |
| `node kit/check.js <workbench>`, the in-page `eval` agent (§11.3, §11.4) | Not built |
| Usable with no interface | There, unnamed: `kit/page` and `kit/page/host/session.js` run without a DOM |

`grep -rnE 'reveal\(|lab:(program|view|param|node|book)|Workbench\("|Skin\("|window\.claude|\.lab\(' kit` finds nothing.

**To reuse.** Almost every verb already has its function:

| Job | Where |
|---|---|
| Load a glue or a preset; one diagnostic shape; the plan | `kit/page/host/load.js` (`loadWorkbench`, `loadPreset`, `hostDiagnostic`), `sources.js` (`importedPackages`) |
| Check packages, examples, refusals, composition | `kit/package` (`loadPackage`, `checkExamples`), `kit/compose` (`composition.check`, `.plan`) |
| Tests | `kit/page/tests.js` (`runTests`) |
| Play as the page does | `kit/page/host/session.js` (`createSession`) |
| Taps, state, record, replay, "would this be refused?" | `kit/run` (`createRun`, `run.tapped`, `.state`, `.record`, `replay`, `.refusal`) |
| Why a part was rebuilt | `kit/build/why.js` |
| Render views; seeded interactions | `kit/page/host/view-check.js`, `view-fuzz.js` |
| A package's reference text | `kit/package/reference.js` |
| Node only: folder to files | `scripts/pkg/dir.js` |
| The nearest thing to a whole check | `scripts/roll-trial/checker/leg.js`, with its loader env in `scripts/lens-trial/checker/env.js` |
| Browser probe, server | `scripts/roll-trial/probe.js`, `scripts/serve` |

What is missing is one front door.

## 2. Kicking the tires

A two-part composition that is not a game: a synth voice and a step sequencer (`scripts/workbench-trial/fixtures/packages/{voice,keys}`), copied out, with a glue wiring `seq.out.played` to `lead.in.note`. Two planted faults, rehashed with `scripts/pkg/hash.js`:

- `keys.runtime.js`: a second `events.played.push` when `s.beat === 5` (the max is 1).
- `voice-face.js`: `set snapshot` reads `s.reads.missing.name`.

| What I did | What happened | Rule it implies |
|---|---|---|
| `node scripts/pkg-trial/check.js <pkg>` on each | "no violations", exit 0, both | **A.** A check says what it did not run |
| Gave `keys` a listed example; checked again | Still "no violations": examples are built, never played. Only a manifest test showed N002 (as H007) | **B.** `check` plays what it checks |
| Looked for a command that plays a glue | None. Trial checkers want their own folder shapes (roll's: exactly one package) | **C.** Any glue plays with one command, and no agent writes a script to see a diagnostic |
| Wrote a 30-line script instead | It needed a loader env imported from a trial's private checker; `kit/run`'s README starts from an already composed record | C |
| Read `run.diagnostics` | N002 at T=5/4 with the part. No file, line or `fix:`; the type has no `member` (`kit/run/codes.js:31`) | **D.** Every diagnostic names part, member, place and remedy |
| `pkg-trial` on the failing test | `fix: undefined`, placed at `wb-package.json:1` | D |
| Asked `run.why()` | "why: 0 rebuilds in the run log". Nothing about the stopped part | **E.** "Why" explains stops |
| Read the stopped part's state and view snapshot | State reads normally; the snapshot says `"live": true`; `status().halted` is null | **F.** A report says which parts stopped, and when |
| Looked for the view fault in Node | Silent: no element runs | A |
| `fuzzWorkbench(loaded, { seed: 1, steps: 120 })` | Found N002 with a "shortest" reproduction of 37 interactions. Time alone causes it | **G.** Try zero interactions first |
| Opened the page (`serve.js`, `sleepy query --selector '#diag'`) | Both shown, with good messages: H015 (element), N002 (run) | **H.** The page knows; give it out as data, by a call |
| Looked for a page API; `sleepy console` | `main.js` sets no global; the console is empty. A browser agent scrapes `#diag` text | H |
| Gave `--wait-for` a promise | Read the page at "starting…" with 0 diagnostics: it looked clean | **I.** The page says when it is ready |
| Served files outside the repo | `serve.js [port] [root]` serves one root, and the page needs the kit under it. I copied the files into `local/` | **J.** A browser check serves kit and target from wherever they are |

Not probed: N018 (same path as N002, `kit/run/part.js:190`), a render view's fault (the load already lists W codes), stack traces out of `data:` URL modules. Open in `job`: a lone holder's `to` members have no part behind them, so their records are not checked (`Zu4SlP`); a test cannot name a family member (`D2DeV2`); a hand-in passed every check and its clicks missed (`boKst7`).

**Rules A to J are the acceptance criteria.**

## 3. LoadHigh as prior art

`ldh` (`/Users/ben/git/loadhigh`; `ldh <verb> --help`; `project/design/07-toolchain-cli.md` there) already answers most of this for Game Boy games.

| Carry over | Why |
|---|---|
| Bare primer, verbs by class, one example per verb; `help <CODE>`, `codes`, `recipes`, `traps`, `exit-codes` | Builders praise it (`project/2026-11-23-shmup-dx-cli.md` there) |
| `check` gives every diagnostic with place, code and remedy | In the kit's printed form, which agents already meet |
| `run --state`: a row per field, under the paths tests use | One builder: "`--state` printing raw fields was my debugger" |
| `trace`: one JSON record per tick, same input same bytes | It diffs. Here, per instant |
| A stopped run still prints what ran; an input nothing reads is a warning | Silence reads as success |
| `test`: a row each, both values on failure; skipped is never passed | Rule A |
| The JSON envelope `{ok, result, warnings}` / `{ok, error: {code, exit, message, remedy}, warnings}`; errors as `<tool>: <code>: <message>` then `remedy:` | `ldh` moved to its sibling gbcli's shape after an audit found three (`project/2026-11-09-cli-conformance-audit.md` there). Do not make a fourth |
| `--wall-guard`, exit 3; files named from the working directory; one meaning per flag | From the same audit |

| Do not carry | Why |
|---|---|
| `--logic-ticks`, `--keys START@30`, `--scene` | Time is rational seconds and parts tick at different rates; inputs are records, not buttons |
| `build`, `oracle`, `measure`, `budget`, `--target` | A run has one executor and no cost model; `replay` is the determinism check |
| `lint`, `fmt`, `fix`, `--rev` | `wb` writes no source |
| `ir` | No agent has needed it yet |

The same builder's costliest problem was things "that check and run but do not build". The kit's twin is rule B.

**Interpreter.** `ldh-interp` runs a whole program (scheduler, memory, debug checks, framebuffer, tests) and is the reference the ROM is compared with. `kit/interp` walks one Kernel's IR, is the reference the emitters are compared with, and has no scheduler; a workbench's program-level executor is `kit/run`, on emitted JS (`kit/run/compile.js:9`). No second run-level interpreter is needed. `kit/interp` also has a per-node hook with spans and values (`onNode`), which `kit/debugger` uses for fields pixels; it could later step one lambda of one instant.

**Checker.** `ldh check` is one entry with one diagnostic type. The kit's checks are split by stage and letter across modules, which is sound, and `hostDiagnostic` already unifies their shape. Missing: the single entry, a place and remedy on run diagnostics, and `help <CODE>` (`kit/docs/codes.md` covers letters and common codes).

## 4. The shape

```
kit/lab/          Node-free: a loaded workbench and an env in, plain data out; formats rows and JSON. Every decision.
  |-- scripts/wb/     argv, files, data: URLs, serving, spawning sleepy, exit status
  |-- page global     calls from the page's own session and blob: URLs
```

```js
open(source, env)        // loadWorkbench or loadPreset
play(loaded, { seconds, seed, inputs, taps }, env)   // -> Report
check(loaded, env)       // -> Report
show(loaded)             // -> parts, ports, wires, params, Controls, views
format(result)           // -> the rows both faces print

Report = { target, played: { seconds, seed, inputs } | null,
  diagnostics: [{ code, severity, source, part?, member?, view?, T?, file?, line?, message, fix }],
  parts: [{ name, state: "running" | "stopped" | "no runtime", at, code? }],
  views: [{ address, kind: "render" | "element", checked }] }
```

`play` drives `createSession` with hand-fed frames, as `view-check.js` does, so it reports the page's H codes as well as the run's N codes. The loader's env is already injected, which matters: `data:` URL imports fail in an artifact and `blob:` works ([M0](2026-11-23-m0-platform-probe.md)).

### Choices

| Choice | Recommended | Passed over, and when to pick it |
|---|---|---|
| Where the core lives | `kit/lab/`, importing from `kit/page/host` (move those modules up later if that reads wrong) | Inside `kit/page/host`: hides a library in a host. `scripts/`: Node only, so the page needs a twin |
| `check` and `run` | `check` does the static work, then plays the target, its examples and tests; `run` plays one target and answers questions | `check` static only, as `ldh`: pick it if playing makes `check` too slow to run after each edit (not measured) |
| Play length | 4 s of workbench time, no inputs (`--for`); the last line always says what was played | "Until quiet": a ticking part never is. A clock `"none"` target has no seconds: its instant at 0 and one per input |
| Sessions | None: each command loads, runs, exits. `--at <T>` replaces step and rewind; a record file replaces a session | A daemon: when load time measurably hurts, or a terminal agent must watch a person's live session |
| Inputs | A file of run log entries (`control`, `param`, `in`), the kit's format | View events (`wb-grip`, `wb-control`) as a second kind: when a gesture needs debugging. A key script: no |

## 5. The verbs

A target is a glue file (its packages are the folders beside it that it imports, as on the page), a package folder, or `<package>/<example file>`.

| Class | Verb | Does | Exit 0 / 1 |
|---|---|---|---|
| Help | `wb`, `<verb> --help`, `help <topic or CODE>`, `recipes`, `version` | No preconditions | 0 |
| Read | `wb show <target>` | Parts, ports with seams, wires and conversions, params, Controls, views, each by the address other verbs take. The composing aid | 0 |
| Read | `wb check <target>` | Load, compose, UI, render check, examples, refusals, tests, then play | clean / a finding |
| Act | `wb run <target> [--for <s>] [--seed <n>] [--inputs <file>] [--at <T>] [--state[=<part>]] [--tap <part>.out.<output>] [--trace <file>] [--record <file>]` | Play and report | no run error / one |
| Act | `wb why <target> <part>` | Why the part stopped or was rebuilt, and what it last took and pushed | 0 |
| Act | `wb test <target> [--only <test>]` | Manifest tests, a row each | all pass / any fail |
| Act | `wb fuzz <target> [--seed <n>] [--steps <n>]` | Seeded interactions, the empty sequence first | none found / one |
| Act | `wb replay <target> <record>` | N005 where it diverges | same / diverged |
| Act | `wb shot <target> <view> --out <png>` | Needs a browser (§7) | 0 |

All take `--json`; what runs takes `--wall-guard <seconds>`. Exit codes, the house table: 0 clean; 1 a finding; 2 bad invocation; 3 `wall_guard`, with the report so far; 4 the target cannot be read, or `run` was given one that does not build (`check` answers 1); 5 a tool is missing or cannot start, or `wb` itself failed. An unknown part, port or view is exit 2 listing the ones there are.

### Mocked output for the planted faults

No `wb` exists. The N002 and H015 sentences are the kit's real ones; a `fix:`, file and line on a run diagnostic are new work (leaf 2).

```
$ wb run <glue>.js
<package>/<file>.runtime.js:<line>: N002 <part> at T=5/4: part '<part>': events.<output>: 2 records, and the runtime declares at most 1 per step (events: { out: { <output>: … } })
  fix: push at most <max> a step, or raise events.out.<output>
stopped   <part>   at T=5/4  N002
running   <part2>
not run   <part2>.view.<view>   custom element: --browser runs it
played 4 s, seed 0, no inputs: 1 error, 1 view not run
$ echo $?
1
```

A push to no member (N018) has the same shape, with the member:

```
<package>/<file>.runtime.js:<line>: N018 <part>.<port>.<member> at T=<T>: <kit/run's message>
  fix: push to a member of <port>: <member1>, <member2>
```

With `--browser`, the `not run` line becomes:

```
<package>/<module>.js: H015 <part>.view.<view> threw when it was set a snapshot: <the browser's message>; part <part> is shown by its text until its next rebuild, and the run goes on
  fix: a view maps its snapshot to the page and decides nothing: make its snapshot setter total
```

```
$ wb why <glue>.js <part>
<part> stopped at T=5/4 (N002). Its last good step, at T=<T>, pushed <n> records on <output>.
<part2>.in.<input> got nothing after T=<T>. 0 rebuilds.

$ wb run <glue>.js --state=<part>
<part>.<field>             <value>
<part>.<list>[0].<field>   <value>
stopped <part> at T=5/4: this is its last state
```

## 6. The browser face

> **Superseded 2026-12-04 (Ben):** with the kit moving to one Rust core, the in-page agent's one tool takes a Bench snippet that calls the `wb` verbs as functions, and the core checks and runs it, not JS `eval` over a `wb` object. See *the in-page agent keeps one tool* in the [delivery decisions](2026-11-23-delivery-decisions.md).

"Browser-bound" means three different agents.

| Agent | Reaches the lab by | Verdict |
|---|---|---|
| **In the page**: the workbench's own helper, in an artifact or not | A tool the page defines (M0 ran one `sample` call with a page tool) | Build |
| **Driving a browser** from outside (a Chrome extension, an in-app browser, `sleepy`) | JavaScript in the page: `window.wb` | Build |
| **In a chat beside an artifact**: reads and writes its files and database, runs no code in it | The page writes its report to the artifact's `db` (M0 saw a chat's write reach an open page; the reverse path was used to read the probe's results) | Ask (§11) |

```js
await wb.ready                       // mounted, or failed with why
wb.report()                          // the live session: diagnostics, stopped parts, views
wb.show()
await wb.check()
await wb.run({ seconds, inputs })    // a fresh headless session; the person's is untouched
wb.send(<run log entry>)             // acts on the live session
wb.hits(<view address>)              // each gesture element: does a point at its center reach it?
wb.text(<result>)                    // the rows wb prints
```

Each returns the `--json` envelope, plus what only a browser knows: H015 and the uncaught errors the page already catches (`kit/page/host/main.js:54`). The in-page agent gets one `eval` tool over `wb`, as §11.4 and the DMG Workbench do (one tool per verb would suit a model that writes JavaScript badly). Auto, ask and read-only gate `send`, decided in the library.

**Not checked:** that the whole host page, which fetches package files, runs inside an artifact. M0 and the [UI probe](2026-11-25-artifact-ui-probe.md) tested primitives and their own pages. Leaf 6 starts there.

## 7. sleepy, optional

Without it, `wb` does everything except run custom elements and lay out pages. It says so (`not run …`) and does not fail a target for it. No new dependency: `wb` spawns `sleepy` if present, as `scripts/shader-diff/sleepy.js` does. An agent with any other browser opens the page and calls `window.wb`.

| `--browser` adds | How |
|---|---|
| Element views run; H015, H016, uncaught errors | `wb.ready`, then `wb.report()` |
| Hit tests (`boKst7`) | `wb.hits`: `elementFromPoint` at each gesture element's center, through open shadow roots, which selectors cannot reach. `sleepy click` also refuses a covered target, with real input |
| Screenshots | `wb shot`, scoped to the view |
| Sideways overflow | `sleepy overflow` (the document only, not clipping inside a view) |
| Console | `sleepy console`, for what a package logs itself |

It adds no drag (sleepy has no drag verb), no judgment of how a picture looks, and no engine but WebKit. `--browser` with no sleepy, or in a sandbox where it cannot start, is exit 5 with the remedy. `wb` serves kit and target from two loopback roots (rule J).

## 8. Beyond the founding examples

| Part of the contract | A non-game it must serve |
|---|---|
| `check`, `show`, refusals before any run | Page Layout's sheet and held typefaces (`scripts/holder-dogfood/tasks/sheet2.md`): the failure is in the document, not a frame |
| `run`, `--state`, `--tap`, N002 | The synth, mixer and sequencer: several tick rates, Events between packages |
| N018, `member`, `to` families | The sequencer of `tasks/orbits2.md` playing held instruments |
| Clock `"none"`, demand parts | The Lens Bench (`examples/lens`), which has no seconds |
| A package with no runtime | A shader language: `check` passes it, saying `no runtime: not played`. `load.js` (`finish`) refuses it today |
| Views, hits, shot | The synth's custom element faces |

## 9. Build plan

Smallest useful first; red/green; tests drive the binary on fixture copies and assert bytes and exit codes.

1. **`wb run <glue>`**: `open` and `play`, rows and `--json`, stopped parts, unrun views, exit codes, primer. Done when §2's composition prints N002 and exits 1 with no script. With `Zu4SlP` (a), this is what the stage 2 dogfood (`6fLk0v`) needs.
2. **Run diagnostics carry `member`, `file`, `line`, `fix`** (`kit/run`), and a warning for a `to` member with no part behind it (`Zu4SlP` (b)). `D2DeV2` item 1 stays its own leaf.
3. **`wb check`**, with package folders and presets as targets. New trials call it instead of copying a checker; recorded ones stay frozen.
4. **`show`, `help <CODE>`, `recipes`.**
5. **`--inputs`, `--state`, `--tap`, `--trace`, `--record`, `replay`, `test`, `fuzz`, `why`.**
6. **The page face**, starting by loading the host page in an artifact.
7. **`--browser`**: serving, `hits`, `shot`.
8. **Later, if asked for:** stepping a lambda under `onNode`; view events as inputs; a live session.

## 10. Dogfood

After leaves 1 and 2, before leaf 3 freezes the names, with the help pages of unbuilt verbs written on paper.

- **Legs:** blind, Sonnet and at least one Haiku, never Opus. Each gets `START.md`, `API.md`, the task, the rules, the check, and `wb` to explore through its own help.
- **Task 1 (synth, terminal):** §2's two faults and one more that needs an input to appear. Say only that it misbehaves.
- **Task 2 (Page Layout, terminal):** compose a sheet from given packages, with a family so N018 is reachable.
- **Task 3 (browser only, after leaf 6):** find the element fault and a covered control.
- **Measure:** faults found and correctly explained; wrong "it is clean" claims (target none); scripts written to see something (target none); verbs and flags guessed. Read each report by hand, change the design, rerun.

## 11. Questions for Ben

1. **The name.** `wb` and `window.wb`? It becomes vocabulary in every doc and prompt. `kit` is the alternative; `lab` is the proposal's word but reads as a place.
2. **Does an unrun custom view pass?** Recommended: yes (exit 0), with `1 view not run` in the last line, so a machine without sleepy can finish. Failing it makes "not checked" impossible to miss, and makes element views a macOS privilege for terminal agents.
3. **Must the chat-beside-an-artifact agent be served?** It costs the artifact a `db` capability and needs the page open. Recommended: park it.
4. **Does a published workbench carry the lab** for any visitor's agent, or only in a development mode? Recommended: always, read verbs open and `send` gated by the mode.

## Rulings

**Ben, 2026-11-29, session 20:** "Yes to all recommendations." So: `wb` and `window.wb`; an unrun custom view passes, and the last line says so; every published workbench carries the page face, reading open and `send` gated by the mode. (Ben then asked what "the lab" is in question 4: it is this draft's word for the library and its two faces, that is, whether a published page includes `window.wb`.)

On question 3, Ben: "No need to serve the agent chatting beside an artifact yet—we will eventually have this auto-adopt Claude's agent when hosted as an Artifact, or fall back to an API-key based flow (pasted into the front-end or drawn from .env) otherwise." The agent inside the page is that later work.

Integrator's decision, open to overruling: the library is `kit/wb/`, not `kit/lab/`, so one thing has one name. Wherever this draft says `kit/lab` or "the lab", read `kit/wb`.
