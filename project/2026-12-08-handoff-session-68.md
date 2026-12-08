# Handoff: session 68 (2026-12-08)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. **v1 now has a root, `hgvI5J`**, with a working definition for Ben to correct (its description), and every older root was triaged into it, cancelled or backlogged ([the triage](2026-12-08-v1-triage.md)).

## Headline

Ben confirmed the FM synth keeps up on his M1 Air (loRuJ5 closed). This session:
- reviewed all of session 67's unreviewed commits;
- added the hold gesture and gave the FM synth a piano;
- designed the `bensyverson/wb` bootstrap and wrote `guide/`, the Bench guide a model reads;
- made `wb bundle` check before writing;
- built a cross-model trial runner and started its first run;
- triaged every open task against v1.

Both pages are republished at 16aa21ea: the FM synth with the piano at https://claude.ai/artifact/TMrgS3upHiaDMeYtZy9fke and Lens Bench at https://claude.ai/artifact/YCU7EBwPc3ZgUhpN6pBW2Z (private).

## What landed (all on `main`, from 313988a4)

| Commit | What |
|---|---|
| 76a5ee8d | [the hold gesture design](2026-12-08-hold-gesture-design.md) |
| cfc202f0 | [the wb bootstrap design](2026-12-08-wb-bootstrap-design.md): docs-only repo, SKILL.md router by place, token budgets, Ben's rulings, `wb help`, forks |
| 2014ced6 | rev68a: the compiled engine's initializer memo answered for another program's initializers (ran past a trap) |
| 8645f90f | rev68b: an optional name written over `none` as a quoted text; two omitted fields inserted into one call ran together |
| f849fe6e | rev68c: a view kept the old package files' reads; one late answer froze display frames as long again (cap 250 ms) |
| 0316750b | `guide/`: SKILL.md, start, places, ten topic pages (traps and recipes in LoadHigh's shape), skeleton; a test checks every ```bench block and holds the first read under 8,000 tokens (measured 6,350) |
| 16aa21ea | `on: hold(<input>, <index>)` for .triggers/.buttons ([gesture.hold]); data-held from every source; the FM synth's piano (keyboard.bench). ABI: hold_mark |
| e52b68e0 | `wb bundle` checks every file first and refuses on errors (`--allow-errors` keeps the old way) |
| 19c4ba5f | `scripts/release-wb/assemble.sh` and `scripts/guide-trial/` (four models, three tasks, check and tally) |
| c8a00975 | the v1 triage doc and six backlog entries |

## Rulings this session (Ben)

All are recorded in the docs named.
- **Token budgets** ([bootstrap design](2026-12-08-wb-bootstrap-design.md), "Token budgets"). 8,000 for the first read is a target. Quality comes first: if small models fail, the answer is a rewrite, a more compact form or a higher limit.
- **Agent docs say only what is non-obvious or not guessable.** Never list in prose what the model can list itself.
- **Trial models**: Haiku above all, plus Sonnet, DeepSeek v4.1 via OpenCode and Qwen4 via pi.
- **The book** (v1 root note; leaf `8CrETp`). Not every workbench needs a full book, but the authoring agent offers one. If the person declines, the workbench gets a shorter interactive Quick Start. Examples to study: Skate (`local/form-skate-workbench.html`) and the compiler workbench's book. Ben may send more.
- **LoadHigh's help as the model**: `wb help` serving the guide from the binary (leaf `vVX6Pa`).

## Rulings made by the main thread (for Ben to check)

- **The hold gesture reuses `.triggers`/`.buttons`.** It is not a new phase type. A slide moves the hold. A slot is drawn held whatever holds it.
- **A place held by several sources stays on until the last lets go.** That covers a pointer, a key and MIDI, and the count is per place (rev68d finding 2, in flight).
- **The `guide/` source lives in this repo**, and `assemble.sh` copies it to `wb`. `reference/` sits at the wb tree's root.
- **`wb bundle` refuses on errors by default.**
- **The pacer's rest is capped at 250 ms.**
- **Several omitted fields join at the write layer** (`join_inserts`).
- **The v1 definition itself** (root `hgvI5J`, five items).
- **`r5jDw0` (retire the JS kit) is blocked by `WNkXMX`** (republish the gallery), so the JS gallery is not deleted before its Bench rewrites exist.

## For Ben

1. **Qwen via pi**: Ben said yes (2026-12-08). The three legs started at wrap-up (log `/private/tmp/claude-501/s/902902433136/scratchpad/trial68-qwen.log`).
2. **The bootstrap forks** (leaf `NLtPjI`). Fork 1 is a Claude.ai user outside his org: the page cannot be published unread, and artifact types are org-only. The recommendation is the public page's in-page agent plus paste or drop. Also: whether he can set up an artifact as a type in his org.
3. **The triage's "for Ben" list** ([the triage doc](2026-12-08-v1-triage.md)). The gallery (v1.5) is the largest item and was never planned: seven rewrites, two of them founding. Item 2 has no performance budget. The book has no scope yet. `wCaxl0` and `0U1UjY` were closed as superseded, not decided.
4. **Budget numbers** (600, 3,000, 1,500, 2,500) are the main thread's. LoadHigh held its primer to 1,500.

## In flight at handoff

- **rev68d is integrated** (the commit after c8a00975, with this handoff). It lets go of holds on window blur and a hidden tab, counts each trigger's holders, refuses the context menu on a hold and deletes `Downs::clear`. Known limits: `.buttons` records are not counted (a key and a pointer on one button can still end it early), and a MIDI device that sends two note-ons with no note-off now needs two offs.
- **Arm A's first numbers** (`scripts/guide-trial/check.sh` per leg, `tally.sh ~/wb-trials/2026-12-08`; mechanical only, and the reports are not read yet). 8 of 9 Claude and DeepSeek legs pass every check. Sonnet takes 99 to 177 s (difficulty 2, 8 to 9 guesses), Haiku 159 to 229 s (difficulty 3, about 10 guesses), DeepSeek 533 to 1,055 s (difficulty 3, 12 to 15 guesses). The miss is epidemic-haiku: K004, its manifest names a file not in `files`. Its report blames the `wb package hash` step, which has no manual path. It also names: shell.md's install pointing at a clone while SKILL.md says not to; `core.wasm` vs `wb_wasm.wasm`; no plot or axis recipe; that `.number` draws a slider is never said; `Color`'s origin; and rule-id references outside the checkout. **The harness, not only the guide, sank epidemic-haiku.** Its first shell line (`cp -R … && mv …`) was refused by the dontAsk allowlist, which refuses a compound line unless every part is listed, and also refuses `for`, `;` and redirects to /tmp. It then made only 4 Bash calls and never saw its K004. Sonnet met 4 to 12 refusals per leg and worked around them. Each leg could revise freely within its run (16 to 17 `wb` calls for Sonnet and Haiku on drums), but no leg got a second round with our checks' results. **Before arm B, rerun arm A with the Claude legs in Claude Code's OS sandbox** (`sandbox.enabled` plus auto-allow for sandboxed Bash in a per-leg settings file) instead of the allowlist, so the two arms compare the guide, not the harness. **Still a suspicion to weigh: the manifest hash is a trap for small models.** Consider making `wb bench check` fill or ignore hashes while a package is being authored. Qwen4 via pi finished after the handoff: drums 5/5 (350 s), epidemic 4/5 (199 s; its one fail is WB007, a panel that overflows its cell; Ben ruled overflow is not a defect, so read it as built), pendulum 5/5 (275 s), difficulty 3, 14 to 18 guesses.
- **The guide trial's first run** (Haiku, Sonnet and DeepSeek on drums, epidemic and pendulum; legs in `~/wb-trials/2026-12-08/`; log `/private/tmp/claude-501/s/902902433136/scratchpad/trial68.log`). Next: `scripts/guide-trial/check.sh` on each leg, then `scripts/guide-trial/tally.sh ~/wb-trials/2026-12-08`. Read each REPORT.md as design research (`project/dogfooding.md`), with Haiku first. Findings go in a dated doc. Two items are held for Ben's yes on Qwen: the guide leaf's dogfood criterion and the v1 leaf `ypfWEI`.

## Next, in order

1. Tally and read the guide trial: it is **arm A**, the help read up front. Then run **arm B, dream code first** (leaf `NN5lWK`, Ben's question, 2026-12-08): the same tasks and models, with the leg first writing its dream code in JavaScript before opening the docs: a fluent builder of composable parts, customized with lambdas, and example Programs, as Manuel's original prompt asked (in our own words: no verbatim reuse). Then it migrates the design to Bench (Ben, 2026-12-08; the leaf's note has the full arm). A blind judge scores each arm's language for its domain. The verdict decides whether guide/start.md teaches examples first. Then fix the guide from the findings and rerun.
2. **vVX6Pa** (`wb help` from the binary) and **8PvqKb** (CLI messages cite `kit/bench/` paths). These are best done together.
3. **The CDN loader** (leaf `7I6SDe`, Ben: "let's figure it out"; [design](2026-12-08-wb-bootstrap-design.md), "The CDN loader"). The runtime goes on npm, and the artifact is a small loader Claude writes whole, loading by `<script src>` from jsDelivr as artifacts load Three.js. Probe a ~10 MB script and the blob worker in a real artifact first. Ask Ben before any npm publish. Ben (2026-12-08): in Claude Code, fetching or building the single-file page and republishing it stays the default; the CDN loader is for Claude.ai, if Claude.ai restricts that. It likely replaces `c2okgM` and Fork 1's workarounds there.
4. **Agents check their own work with `wb` alone** (Ben's question, 2026-12-08). The trial's check had a browser step the legs lacked. `V4YhK9`: a verb that prints the page's Diagnostics at real pane sizes. `jKEgqR`: `wb play` drives gestures and the form, draws the panes at T, and reports audio levels. Ben added (2026-12-08): text equivalents and a CLI-only mode. `OTFyKs`: the page prints its diagnostics to the browser console (small, first). `QhbqGq`: `wb run`, a workbench executed headless and driven by commands on stdin; V4YhK9 and jKEgqR are built on it. `JeBOAg`: `wb` controls a live page in a real browser with the same commands (design first). Then the guide's "done when" and check.sh use the same verbs. **Layout findings are information, not defects (Ben, 2026-12-08),** unless the author declared the box must fit: it applies to all of these and to the page's WB007.
5. v1.1 bootstrap: `c2okgM` (the page loads sibling content files), `anSWom` (wb embeds its core), then `zP1KTH` (the release).
6. The book's design (`8CrETp`, a decision: Opus, then Ben).
7. **K89DIy**: a bundled page shows a false `page.bench` E005 for about 4 s at load. A person sees it.

## Open

- **Prerelease at wrap-up** (`npm run test:prerelease` at 8317bf47, under the load of the running trial): test:kit 5,270 (5,243 pass, 27 skipped, 0 fail); prerelease JS 710 (709 pass, 1 skipped, 0 fail); the Rust prerelease-ignored tests: 36 pass, 0 fail.

- **Issues filed this session**: C8KSPq (package-file versions held for the run's life), mXysUC (measure print_inits per hit), 8PvqKb, K89DIy. All are moved under v1.
- **Hook timing**: `cargo test` ran 46 to 75 s under the load of 5 to 9 agents, against a 30 s budget. Check it at low load before marking anything prerelease.
