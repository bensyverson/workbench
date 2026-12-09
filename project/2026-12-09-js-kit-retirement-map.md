# The JS kit's retirement: the map of every live reference into kit/ (2026-12-09, leaf NSEkRU, stage 1)

> **Status: stage 2 done (2026-12-09).** Executed with the integrator's answers to the OPEN items (1 spike/ deleted, each spike has a findings doc; 2 crates' wasm tests kept, the Stack paragraph's sentence widened; 3 README Quick Start rewritten around `wb`, `test/readme.test.js` deleted; 4 moot, see below; 5 `bench/GLOSSARY.md`; 6 scripts' Rust-read fixtures left; 7 two rulings reworded; 8 `panel-tables.mjs` kept). Deviations from the map: `scripts/shader-diff/sleepy.js` imported `kit/harness`, and `gpu-parity` has its own `findSleepy`, so it was deleted, not moved to `scripts/sleepy/`; `scripts/api-pilot/count-tokens.js` (live: the guide's token counter) moved to `scripts/count-tokens/`; `panel-tables.mjs` read `kit/panel/measure.js`, so its `COVERED` table is inlined in the script (`--check` is current); `scripts/panel-font` is deleted and `crates/wb-panel/src/font.rs` is now a frozen file; `interp-speed/{time.mjs,fm.js}`, `peg-profile/{fm-js,fm-variants}.mjs` and `bench-lang-trial/check-r8*` (JS twins) were deleted; `kit/<x>` mentions in comments became "retired JS <x>" (a pointer, not a path). The last commit that holds `kit/` is `f17fc1ef`. The text below is the plan as written.

Ben ruled on 2026-12-04 ([delivery decisions](2026-11-23-delivery-decisions.md), "One Rust core") that the JavaScript kit retires. It never did: `kit/` still holds 564 test files and about 1,000 `.js`/`.mjs` files, `npm run test:kit` runs 5,270 tests, `npm test` loads `kit/test/verify-lowering.js`, and `scripts/wb` is the old CLI. This is the map for stage 2. Nothing was moved or deleted to write it. The last commit that holds `kit/` is `f17fc1ef` (the base of this worktree; stage 2 re-reads `git rev-parse HEAD` and names that commit in its message).

How the map was made: `grep -rIlE 'kit/'` (and import-pattern greps) over `web/ test/ spike/ guide/ crates/ examples/ scripts/`, the root files and every README outside `project/`; `find` counts per folder. Counts are of files, not lines. Scripts' static-import counts only see `from "../kit/..."`, `import("../kit/...")` and `require`; other couplings (spawned `wb.js`, `cp kit/...` in a shell script, `examples/gallery` JS) were grepped apart.

## What actually reads kit/ (code, not comments)

Only `kit/bench` is read by anything that is not itself JS kit. The Rust crates read no other kit folder; every other `kit/<x>` hit in `crates/` (about 280 lines, 18 folders) is a comment, a doc string or a README sentence naming the JS module as a behavioral reference. `web/` reads nothing from `kit/` (two comments in `web/test/`). `guide/` cites `reference/<FILE>.md` (the release's names), never `kit/`. No Rust test regenerates a golden: the only `node` the Rust tests spawn is `node --check` on a bundle and `scripts/loader-e2e/check.mjs`; the goldens are read, and their panic messages say "run `node scripts/parity/parity.js <job>`" (text to rewrite).

## Decisions

### A. kit/bench: MOVE

Proposed new home: **`bench/`** at the repo root, the same inner layout (`bench/LANGUAGE.md`, `MODULES.md`, `VIEWS.md`, `WORKBENCH.md`, `BOOK.md`, `VIEW-CODES.md`, `README.md`, `packages/`, `examples/`). Why top level and not beside a crate: nine crates (bench-check, bench-eval, bench-gpu, wb-core, wb-workbench, wb-cli, wb-package, plus the stamp and release script) read it, so no one crate owns it, and `bench/` names what it is, the language's own documents and packages. Rejected: `crates/bench-check/` (reads packages, but the docs are read by others) and `guide/` (hashed into the core stamp, token-budget tested, a different reader: a model building a workbench, not a spec).

Every path that must change with it (`kit/bench/` becomes `bench/`; line numbers are at `f17fc1ef`):

| Where | What reads it |
|---|---|
| `crates/core-stamp.rs` 25-27, 49 (and its comment, line 8) | `EMBEDDED_OUTSIDE` entries `kit/bench/LANGUAGE.md`, `kit/bench/WORKBENCH.md`, `kit/bench/packages`; `is_embedded` skips `kit/bench/packages/*.json`. The stamp changes once, by design |
| `crates/wb-cli/tests/it/core_stamp.rs` 46-48, 76-77, 92, 305 | fixture paths written into a temp repo that mirror the real ones; must follow `EMBEDDED_OUTSIDE` |
| `crates/bench-check/src/builtin.rs` 13-16 | `include_str!` of `workbench.bench`, `view.bench`, `units.bench`, `shade.bench` (the built-in packages) |
| `crates/wb-core/src/session/agent.rs` 18, 20 | `include_str!` of `LANGUAGE.md`, `WORKBENCH.md` (the in-page agent's guide) |
| `crates/bench-check/tests/it/coverage.rs` 6, `coverage_views.rs` 13, `coverage_modules.rs` 11 and 13 | `include_str!` of LANGUAGE, VIEWS, MODULES, WORKBENCH: rule-id coverage tests |
| `crates/bench-eval/tests/it/coverage.rs` 5; `crates/wb-workbench/tests/it/coverage.rs` 31 | same, LANGUAGE and WORKBENCH |
| `crates/bench-gpu/tests/it/shade.rs` 13 | `include_str!` of `shade.bench` |
| `crates/wb-cli/tests/it/kit_packages.rs` 20, 44-45; `page_only_errors.rs` 123; `preview.rs` 50; `gpu.rs` 38 | the packages folder (`check.bench` must check clean; copies of `packages/view`). Also rename the file `kit_packages.rs` and its `mod` line |
| `crates/wb-cli/tests/it/release_paths.rs` 57 | `line.contains("kit/")` guards user-facing messages against citing a path the release lacks. Keep the guard (a message must not say `kit/`), and add `bench/` to what it refuses. Its `REFERENCES` list is the bare names |
| `crates/wb-package/tests/it/examples_current.rs` 37 | walks `examples` and `kit/bench/packages` for stale manifest hashes |
| `scripts/release-wb/assemble.sh` 3, 16, 28-33, 133-135, and its README | `refs="$repo/kit/bench"`; the sed that rewrites `kit/bench/<REF>.md` links in the guide into `reference/<REF>.md`; the dead-link regex names `kit` |
| `scripts/gpu-parity/cases.js` 16, 20 (+ comments) and README 30 | `kit/bench/examples/noise-gpu.bench`, `lens-gpu.bench` |
| `scripts/bench-view-dogfood/rehash.sh` 3-11; `scripts/gpu-dogfood/setup.sh` 5, 24 | copy or rehash `kit/bench/packages/{view,shade}` |
| inside `bench/` itself: `packages/check.bench` 2-5, `workbench.bench` 2, `view.bench` 2, 293, 308, 354, 385 (comments citing `kit/bench/...` and `kit/panel`) | rewrite the comments; **editing a package's text changes its hash, so run `wb package hash bench/packages/<name>` after** (`kit_packages` fails stale otherwise) |
| `bench/README.md`, `VIEWS.md` (8), `MODULES.md` (3), `WORKBENCH.md` (1) | internal `kit/...` mentions; relative links to `../../project/`, `../../crates/`, `../../scripts/bench-lang-trial/drafts/` become `../project/` etc. (one `..` fewer) |
| `crates/*/README.md`: bench-eval, wb-workbench, bench-check (3, 300, 360), wb-commands (80), wb-agent (94), wb-ui (3), bench-syntax (3, 86), wb-package (17), wb-cli (12) | links and prose |
| `AGENTS.md` / `README.md` rows | see section F |

Not changed: `guide/` (it already says `reference/<FILE>.md`), `web/` (no reads), `project/` (dated records, left unedited, even where they say `kit/bench`).

### B. The other kit/ folders: DELETE

Everything under `kit/` except `kit/bench` (moved) and the three loose files in C: `agent build core debugger define dialects docs emit harness interp ir lir lower package page panel parse query run seam test vendor view wb workbench zip` and each README in them. Why: each has a Rust replacement (`crates/wb-core`, `wb-run`, `wb-package`, `wb-panel`, `wb-ui`, `wb-agent`, `bench-*`) or is JS-only machinery (`define`, `dialects`, `emit`, `interp`, `harness`, `vendor`, `debugger`) with no Rust twin that the ruling keeps. `kit/vendor/acorn` takes its MIT license with it (README footer to rewrite). `kit/test/verify-lowering.js` goes with its two users (below).

### C. kit/START.md, kit/API.md, kit/glossary.md

- `START.md`, `API.md`: DELETE. `guide/` replaces them; the AGENTS.md row (line 18) points at `guide/` (`guide/README.md` for whoever edits it, `guide/SETUP.md` for the model that reads it).
- `glossary.md`: drop the JS-kit terms (Dialect, Grammar, Definition API, Kernel, Tier/CPU tier/Budget, Seam type, Skin, Reference interpreter, harness terms, etc.) and move only what is still true of Bench to **`bench/GLOSSARY.md`**: Bench, Workbench, Workbench file, Port, Event, Frame, Package, Program, Part, Book, View. Not in `guide/` because the guide is token-budgeted, hashed into the core stamp, and read by a model that needs no glossary. The AGENTS.md row (line 17) points at it. Stage 2 reads each of the 72 lines and keeps a term only if a Rust crate or a Bench doc still uses it; OPEN 5.

### D. Root files

| File | Decision |
|---|---|
| `package.json` | REWRITE. `test`: drop `--import ./kit/test/verify-lowering.js`; the patterns stay for `web scripts crates test` (see OPEN 2). Delete `test:kit`. `test:prerelease`: drop its `npm run test:kit` leg and the `--import`. Drop `bin` (`scripts/wb/wb.js`; the Rust `wb` is `cargo`'s). `typecheck` stays. `inventory` (`scripts/dmg-oracle/inventory.js`) is deleted with dmg-oracle. `serve` stays. `engines`, `devDependencies` (typescript, @types/node) stay: Ben's ruling keeps tsc |
| `tsconfig.json` | REWRITE. `include`: `web/**/*.js`, `scripts/**/*.js`, `scripts/**/*.d.ts` (plus `crates/**/*.mjs` only if OPEN 2 keeps them). Drop `kit/**/*`, `examples/**/*.js`, `test/**/*.js`. Prune the 100+ `exclude` entries to those that still exist (most name deleted trial folders). Stage 2 runs `npm run typecheck` and fixes only what removing the kit's `.d.ts` files breaks in the kept scripts |
| `.githooks/pre-commit` | REWRITE. Keep the typecheck, the three `cargo build ... wasm-dev` + `touch` lines (web's wasm tests need them), `npm test` (now web/ and kept scripts/) and the whole Rust gate. Nothing in it names `kit/` today; the change is only that `npm test` no longer loads the kit. Re-measure the 30 s budget |
| `AGENTS.md` (`CLAUDE.md` is a symlink to it) | REWRITE. See F |
| `README.md` | REWRITE whole. Its Quick Start is the JS kit (fields Dialect, `lowerField`, `emitKernel`, `runCase`; lines 28-199 cite 14 `kit/` paths). Replace with the Rust path: build `wb`, `wb check`, `wb run`, `wb bundle` on an `examples/` file, and link to `guide/`, `bench/`, the crates. The vendored acorn license footer goes |
| `.gitignore` line 15 | REWRITE the comment ("the kit itself has no dependencies") |
| `.agents.yaml`, `.npmrc`, `.github/`, `Cargo.toml`, `rust-toolchain.toml` | no `kit/` reference found; no change |
| `test/readme.test.js` | DELETE with the old Quick Start; see OPEN 3 |

### E. Folders outside kit/

| Folder | Holds | Decision |
|---|---|---|
| `web/` | the page; two comments naming kit (`web/test/host-css-views.test.mjs:1`, `web/test/live-views.test.mjs:57`) | REWRITE those two comments. Everything else stays |
| `guide/` | the Bench guide; `guide/README.md` line 3 and 16 say "kit" in prose only | no path change. Check the two README lines read right after the retirement |
| `examples/` | see the table below | per folder |
| `crates/` Rust source and tests, comments only (about 280 lines: `kit/run` 69, `kit/panel` 33, `kit/page` 33, `kit/core` 27, `kit/view` 26, `kit/build` 25, `kit/package` 18, `kit/seam` 13, `kit/workbench` 10, `kit/zip` 7, `kit/lir` 6, `kit/agent` 6, others 1-2) | REWRITE the reference only: drop the sentence, or name the Rust module. Cannot be done mechanically, because a comment such as "as `kit/panel` does" is a claim about behavior; stage 2 deletes the pointer and keeps the claim if it is about Rust. Do this after the other agents editing wb-core, wb-run and wb-wasm have landed (conflicts) |
| `crates/**/README.md` (21 of them cite `kit/`) | REWRITE: same rule as the source comments; the ones citing `kit/bench` are in A |
| `crates/**/tests/golden/` | KEEP, frozen fixtures. Their Rust tests' panic text says "run node scripts/parity/parity.js <job>" (`wb-panel/tests/it/golden.rs:14`, `wb-ui/tests/it/grips/golden.rs:9`, `wb-base/tests/it/parity.rs:11`, `wb-package/tests/it/golden.rs:12`, doc comments in `bench-eval` and `wb-core`): REWRITE to "frozen; edit by hand with a written reason" |
| `spike/` | audio, editor, worker-check: browser spikes; the JS imports no kit | OPEN 1 |
| `crates/**/tests/*.mjs`, `crates/**/prerelease/*.js` (about 30 files: bench-wasm-check, bench-wasm, wb-run) | node tests that run the wasm builds; import `web/` and wasm, not kit | OPEN 2 |

### F. AGENTS.md, README.md, agent docs

- `AGENTS.md` line 5 (Overview: "a parser for a JavaScript subset, a typed IR, emitters": the JS kit's description), line 7 (Stack: "plain JavaScript ES modules ... code in `kit/` must not import Node built-ins"; the 14 s / 675 / `test:kit` 5,270 figures; "Rust one about 15 to 22 s"), table rows 15-19, local rulings 25, 27, 29 (they cite "kit contract", "founding examples" and the kit; the rulings are Ben's; reword the nouns only, keep their force, and name which ones are written in kit terms in the report). Stage 2 rewrites the Stack paragraph to: Rust workspace, the Bench language, `web/` JS, `scripts/` JS, `node --test` for web and scripts, `tsc` over the thin layer, the hook = Rust gate + web/scripts tests.
- Table rows to write: "Before changing or calling a kit module" (`kit/<module>/README.md`) becomes `crates/<crate>/README.md`; "Before building a language ... START.md and API.md" becomes `guide/`; "When a kit term is unclear" becomes `bench/GLOSSARY.md`; add a row for `bench/*.md` (the language and module specs, with `bench/README.md`).
- `project/agents/*.md`: no `kit/` path, no `test:kit`. Only `project/README.md` Trap line 23 (`local/` probe; "extract an old `kit/`"), which is a trap about the old kit: delete it, since no `kit/` remains to extract (it is a Trap with a stale premise). `project/gotchas.md` and `project/backlog.md` (40 mentions) are dated records: leave.
- `kit/README.md`s inside the deleted folders go with them. `scripts/*/README.md` of kept tools: see G.

### G. scripts/ (84 folders plus `parse-corpus.js`, `subset-survey.js`)

Counts at `f17fc1ef`: tools whose JS imports `kit/` = 52 of 84; their runs folders hold about 2,500 files.

**DELETE (the trial or tool needs the JS kit, a JS package in examples/, or only holds historical runs):** `api-pilot`, `bench-port` (JS originals and checkers; `scripts/bench-port/checker/random.js` is cited in two Rust doc comments as the RNG's reference: rewrite those), `camera-trial`, `compose-trial`, `cpu-depth`, `define-trial`, `dmg-diff`, `dmg-lower`, `dmg-oracle`, `draw-trial`, `drag-trial`, `feasibility`, `fm-synth-bench`, `frame-profile`, `grotesk-trial`, `h3-styles`, `h3-trial`, `holder-dogfood`, `judge-cost`, `lens-bench-golden` (reads `examples/gallery/lens-bench` JS; the golden it fed is in `crates/wb-core`), `lens-bench-trial`, `lens-trial`, `m0-probe`, `m0-probe-pkg`, `m0-probe-ui`, `m4-trial`, `override-bench`, `panel-font`, `panel-trial`, `particles`, `picture-path` (frozen 2026-11-30, names deleted `kit/compose`), `pkg` (Rust `wb package` replaces it), `pkg-trial`, `playground-trial`, `preview-spike`, `roll-trial`, `seams-trial`, `shape-dogfood`, `shape-probes`, `slice-artifact`, `slice-trial`, `stage2-dogfood`, `stage2-probes`, `strings-trial`, `synth-trial`, `tool-dogfood`, `ui-trial`, `um-survey`, `why-trial`, `wb` (the old CLI; `crates/wb-cli` is the Rust one; also removes 14 kit imports and 6 test files), `workbench-design-probe`, `workbench-language-dogfood`, `workbench-trial`, `parse-corpus.js`, `subset-survey.js`. Any `scripts/*/runs` of a kept tool goes too.

**KEEP, with REWRITE of the reference (or the JS arm):**

| Tool | Why it stays | What to change |
|---|---|---|
| `serve` | dev server for `web/` and the bundled pages | README links to `kit/page/host` and `kit/debugger` and a trap citing `kit/page/host/`; `serve.js` comment |
| `parity` (trimmed) | keep only `math-goldens.mjs`, `math-oracle/`, `panel-tables.mjs` (generate `crates/bench-math/tests/golden` and `crates/wb-panel/src/tables.rs` from V8 and the C++ oracle; neither imports `kit/`). Delete `parity.js`, `grips.js`, `ihash.js`, `panel.js`, `playground.js`, `package.js`, `bench-ports.js` (the JS writers). The goldens stay frozen | README: rewrite to say the JS references are retired and name the surviving generators |
| `shader-diff` | only `sleepy.js` (`findSleepy`) is used, by `gpu-parity/cases.js`; `cli.js` and the rest import kit | keep `sleepy.js` (and its test if it does not import kit), delete the rest. See OPEN 4 for where it lives |
| `gpu-parity`, `gpu-dogfood`, `gpu-smoke` | the GPU check | `kit/bench/examples/` and `kit/harness` comments; `gpu-dogfood/setup.sh` path |
| `release-wb` | builds the release tree | A's path edits |
| `gallery-index`, `loader-e2e`, `lens-bench-shots`, `wasm-size`, `compiled-depth`, `page-ask`, `page-cadence`, `page-slice`, `peg-profile`, `lir-counts`, `slow-probe`, `preview-cost`, `claude-ai-probe`, `guide-trial`, `book-trial`, `controls-dogfood`, `control-to-dogfood`, `bench-lang-trial`, `bench-page-dogfood`, `bench-pkg-dogfood`, `bench-view-dogfood`, `bench-wb-dogfood` | Rust-and-Bench tools; no JS import of kit | `bench-lang-trial/check-r8-run.mjs:14` imports `examples/gallery/lens-bench/.../geometry.js` (a JS package that goes): delete that script or its arm; `bench-view-dogfood/rehash.sh`; `book-trial` and the dogfood READMEs: link rewrites; stage 2 smoke-runs each kept tool's tests |
| `interp-speed` | `fm.bench`, `optics-driver.bench` are read by Rust tests in four crates | keep the `.bench` files; delete the JavaScript arms (`fm.js`, `time.mjs` imports `examples/gallery` JS) and the README's JavaScript columns |
| `suite-times` | finds slow test files | `suite-times.js:25` passes `--import ./kit/test/verify-lowering.js`: drop; README says "the kit's own tests are `npm run test:kit`": drop |

**Fixtures the Rust tests read from scripts/ (must survive every delete above):** `scripts/bench-wb-dogfood/kits/{camera,survey}/packages/*` (42 references: bench-eval, wb-workbench, bench-check), `scripts/bench-lang-trial/{checked,legs}`, `scripts/bench-pkg-dogfood/legs/langplay-sonnet`, `scripts/bench-page-dogfood/kept/peg`, `scripts/bench-view-dogfood/kits/peg`, `scripts/interp-speed/{fm,optics-driver}.bench`, `scripts/loader-e2e/check.mjs`. Deleting a `scripts/*/runs` folder is safe for all of these; a stage-2 `grep` of `scripts/<name>` in `crates/` confirms it per folder before deleting. (OPEN 6 asks whether to move them.)

### H. examples/

| Folder | Holds | Decision |
|---|---|---|
| `drag`, `render`, `survey`, `views`, `lens` | JS packages (`*.dialect.js`, `*.grammar.js`, `*.runtime.js`, `*.ui.js`, `workbench.js`); 0 Bench | DELETE |
| `rings.js` | one JS file, tsconfig-excluded | DELETE |
| `gallery/` | 207 JS files (ten old JS workbenches, each with `REPORT.md` / `COMPLETE.md`), plus `gallery.json`, `README.md`, `shots/*.png` (the published gallery, read by `scripts/gallery-index`) | DELETE the ten JS workbench folders (`designed-camera fm-synth glue grotesk grotesk-page lens-bench page-layout playground sequencer-studio strings-layout-sonnet strings-parser-sonnet-r2 virtual-camera`); KEEP `gallery.json`, `README.md`, `shots/` |
| `lens-bench`, `lens-bench-live`, `fm-synth`, `playground`, `epidemic`, `fields-live`, `slow`, `workbench-page` | Bench (`*.bench`, packages, book), 0 JS; read by crates tests and the gallery | KEEP. `fields-live/{bulge,coverage,domain-warp,fields}.bench`: 3 have a `kit/` mention in a comment: REWRITE the comment. `lens-bench` and `fm-synth` READMEs: check for JS-twin sentences. Their manifests' hashes change only if a `.bench` text changes, so rehash after a comment edit |

## Planned stage-2 steps, in order

1. Sync with main; name the last kit commit (`git rev-parse HEAD`) for the message. Build the three wasm-dev artifacts and run `npm test` and `cargo test --workspace` first for a baseline (counts and times), recorded for the final comparison.
2. **Move `kit/bench` to `bench/`** (`git mv`), then apply table A in one pass: Rust paths, `core-stamp.rs` and its test fixtures, the release script, gpu-parity, READMEs, in-package comments. Run `wb package hash` on each of the four packages; run `kit_packages`, `core_stamp`, `release_paths`, `examples_current`, and the coverage tests. Expect the core stamp to change; rebuild the wasm artifacts. (Do this step last among the crate edits if other agents still edit wb-core, wb-run or wb-wasm; it touches `wb-core/src/session/agent.rs`.)
3. Delete `scripts/*` per G and every `scripts/*/runs`; trim `scripts/parity` and `scripts/shader-diff`; `grep -r scripts/<name> crates` for each deleted folder first (the fixtures list above).
4. Delete `examples/` per H.
5. Move the surviving glossary terms to `bench/GLOSSARY.md`; delete `kit/` (everything left: B and C). Delete `test/readme.test.js` (or per OPEN 3).
6. Rewrite `package.json`, `tsconfig.json` (prune `exclude`), `.githooks/pre-commit` (only if needed), `.gitignore` comment. Run `npm run typecheck` and fix only what the deletion breaks in `web/` and the kept scripts.
7. Rewrite `README.md`, `AGENTS.md` (Overview, Stack, table, rulings' nouns), the `guide/README.md` lines if needed, `project/README.md` Trap line 23, every kept `scripts/*/README.md`, and the crate READMEs.
8. Rewrite the comment-only `kit/` references in `crates/` and `web/test/` (last, after the other agents' crate edits land). Rewrite the golden panic messages.
9. Final grep: no `kit/` outside `project/` (dated records), no `test:kit`, no `verify-lowering`, no `scripts/wb/`, `scripts/parity/parity.js`; `find . -name '*.js' -o -name '*.mjs'` outside `web/` and `scripts/` matches only what OPEN 1 and 2 keep.
10. Gate: `npm run typecheck`, `npm test`, `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, the wasm build; compare with the step 1 baseline (the deleted kit tests are the only loss; Rust counts must not drop except for deleted `kit_packages`-style renames). Report the new `npm test` time, which should fall since `verify-lowering` and the kit-importing scripts' tests are gone.

## OPEN

1. **`spike/` (audio, editor, worker-check; about 10 JS/HTML files, no kit import).** It is JavaScript outside `web/` and `scripts/`. Options: (a) delete (the findings are in `project/`; git keeps the spikes); (b) move under `scripts/spikes/` and keep; (c) leave and relax the end-state sentence. Recommend (a) if the three spikes are all reported on in `project/`; stage 2 confirms by grep before deleting.
2. **JS tests inside `crates/` (about 30 files: `bench-wasm-check/tests/*.test.mjs` and `prerelease/*.js`, `bench-wasm/tests/{wasm,lowered}/*`, `wb-run/tests/wasm/replay.test.mjs`).** They run the compiled engine under node, need no kit, and are part of the hook's `npm test`. The end state says "no JavaScript outside `web/` and `scripts/`" and "the hook runs only the Rust gate and web/'s tests". Options: (a) keep them where they are and widen the sentence to "web/, scripts/, and wasm tests in crates/"; (b) move them to `web/test/wasm/` or `scripts/wasm-tests/` (each reads wasm via a path relative to its crate; every `new URL(...)`/`readFileSync` path changes, and the Rust-side `#[path]`/doc references follow); (c) port to Rust `wasmtime` tests (new dependency: needs Ben's yes, and a big job). Recommend (a) now, (b) as a later leaf: it is a path-rewrite of 30 files with no behavior gain.
3. **`test/readme.test.js` and the README Quick Start.** The test runs each README command and compares the output. Options: (a) delete the test with the old Quick Start and write the new Quick Start without a test; (b) write the new Quick Start from `wb` commands and keep a rewritten test (`test/` stays JS outside `web/` and `scripts/`, so it would move to `scripts/readme-check/`). Recommend (b) in scripts/: the test caught real drift before. It adds a dependency on a built `wb` binary in `npm test`, which is slower: if that costs more than a few seconds, (a).
4. **Where `sleepy.js` (`findSleepy`) lives** once `scripts/shader-diff` goes. Options: keep the folder name with one file (misleading), or `scripts/sleepy/sleepy.js` (and update the `gpu-parity` import). Recommend the move.
5. **Glossary terms.** Which of the 72 lines are still true of Bench is a judgment call about words Ben ruled on (nomenclature 2026-11-23). Recommend stage 2 keeps only terms a surviving doc or crate uses and lists every term dropped in its report; Ben vetoes there.
6. **Fixtures in `scripts/` that Rust tests read** (the list at the end of G). They survive as they are in stage 2. Moving them next to the crates that read them (`crates/<crate>/tests/fixtures/`) is a separate, larger leaf. Do it now or leave? Recommend leave: nothing in the end-state criteria needs it.
7. **`AGENTS.md` local rulings written in kit terms** (the "Serve more than the founding examples" and "No lasting JavaScript escape hatch" rulings, lines 27 and 29; the latter now reads as a ruling about the Rust path). They are Ben's words. Options: reword the nouns minimally (stage 2's default, flagged in the report), or leave verbatim until he edits. Recommend minimal rewording.
8. **`wb-panel/src/tables.rs` header** says "Generated by scripts/parity/panel-tables.mjs": it stays valid if `panel-tables.mjs` stays (as decided in G). Say so if Ben would rather the generator also retire (then the file is a hand-frozen fixture, like the goldens).
