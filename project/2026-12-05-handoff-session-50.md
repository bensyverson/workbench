# Handoff: session 50 (2026-12-05)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Ben asked for Sonnet implementers and reviewers, with Opus for design and discovery only (build time ran on Opus as a design piece).

**Bench now has an IR interpreter, higher-order lowering, build time (a Program builds and runs in bench-eval), and the modules checker down to 17 pending rule ids.** The IME undo item closed as a false alarm. Every major commit this session was reviewed; the last two reviews' findings wait as skipped red probes.

## Next

1. **Fix the two review issues, from their red probes:**
   - `HNH82j` (higher-order lowering, 47f6b2f4): `sorted` is quadratic in the IR (40 s for 6,000 reversed items, bench-eval 4 ms); closure-union names collide (V105); a closure passed across unions is refused; `List`'s cell count at a trap; a missing `trap` need for an index store; a semantically trapping constant refused at lowering; a function parameter left to its default. Probes: `crates/bench-ir/tests/review50_ho_probes.rs`.
   - `SAyiir` (build time, e58ba696): name types are global across Programs, so a correct write traps; run-time chains grow `Machine.sites` forever; `[decide.partial-builder]` ends in an internal error. Probes: `crates/bench-eval/tests/review50_bt_probes.rs`, `review50_bt_leak.rs`.
   - Both sets are `red_probe_<name>` tests marked `#[ignore = "red probe: <id>"]` (the gates skip them; `test:prerelease` skips `red_probe_`): rename and unignore each to start red.
2. **The rest of the IR's follow-ups:** `b8GYEY` (core bodies charge cells through exemptions; a `charge` primitive would be cleaner; `splitBefore`, Bytes `filter`/`sorted`, run-time-chosen function values, generic functions as values, entries taking functions don't lower), `ETr1HR` (`--engine ir` refuses a call that leaves off a defaulted argument). Then parity, `2Dcv8Q` (now unblocked; its note has the place-span finding).
3. **Modules, `AhbIZw`: 17 ids pending** (`crates/bench-check/tests/coverage_modules.rs`): data-file names (`GXtglV`, with bt50's proposed seam through the package's files map), `out <port> = <path>` (parser), the run-time and host rules, `decide.gpu` (the parser has no `gpu` word yet), `decide.partial-builder`, `port.shape`, `port.doc`, `settle.param-names`. Also a real `check.code` refusal test, and `names.rs`'s `unexported` tip (always says `export`).
4. **No trial leg checks yet:** 0 of 33 module legs build (13 parser, 20 checker; `modules_legs.rs` pins both lists). That is the measure of the modules work; the stage 2 dogfood (`UMKJAZ`) waits on it.

**Known limits of the Entry-default fix (91800ae4)**, for parity: a `miss` flag computed at place time can let a default overwrite a key another argument added before the store; in `m[k, default: d] += x` the key is stored before the add, so a trap in the add sees it added (noted on `dGWTAM`, no probe yet).

## Waiting on Ben

Nothing blocks. Spec questions answered by the main thread are listed below; Ben may overrule any.

## Ben's rulings this session

- **Bytes takes every list function, the changing ones too** (`D6OMnp`), as Swift's `Data` and Rust's `Vec<u8>` do. `[decide.bytes-lists]` stood as written; the checker and IR changed.
- **The five modules questions** (as the main thread recommended): a one-field case never takes a label, also for a list or map of new names; a name union is written only with the bare name (the case form is A069 with an edit); a statement `match` arm may be a bare assignment (`[rec.match-assign]`); a literal is a per-entry `<T>` only as a lambda result in a typed map field; `[decide.function-holders]` enforced.
- **Function calls stay positional** (`[settle.construct]`); labels only construct records and cases, and in builder steps.
- **The IME undo report was a false alarm:** Cmd+Z was pressed with the Japanese (QWERTY) source active using the Dvorak Z position, so it was Cmd+/; the page matches TextEdit.

## What landed (all on `main`)

| Commit | What |
|---|---|
| `e10c5e23` | The IME event log's Events button (Ctrl+Option+E types a character under some input sources); `crates/wb-wasm/SIZE` to 499,416 (stage 2 checker growth) |
| `d020c506` | Formatter: a comment in a loop header before a one-line block was lost (`PEiQkC`) |
| `5eb67133` | Bytes changing functions; Ben's five rulings; rev50-mod's 18 probes on 4e47687d |
| `0db6f186` | The IR interpreter on heap frames, `wb bench run --engine tree\|ir`; rev50-ir's six probes on 8bb5e109; `Step::Entry`'s default an Option |
| `fdaf77af`, `44e3081c` | Modules: `((P) -> R)?`, data names, Param/param(), site/reads (A070, A071), ports (A072), kit types (A073), Programs are `pub let`; rev50-mod2's 11 probes |
| `47f6b2f4` | Higher-order lowering: lifting, specialization, the closure-union fallback, core bodies, needs; rev50-interp's three probes |
| `e58ba696` | Build time in bench-eval: chains to builder values, checks, hooks, site, reads, the name-type trap |
| `b930e96b` | A union-list field called by name is refused; a case.type-var case's `<T>` is fixed by its lambda |
| `91800ae4` | `Step::Entry` has no default: lowering stores it where the operation runs (`dGWTAM`); the linear-push tests count copies instead of timing (`M22IK3`) |
| `b58df41f`, `00612beb` | rev50-bt's and rev50-ho's red probes, skipped |

## Decisions made without Ben

| Call | Passed over | When the other would be right |
|---|---|---|
| The modules reviewer's unsure findings: a typed name compares with an untyped one; `[typed.value]`'s example corrected to unwrap; a wrong label in a one-field pattern refused; `for (c, v) in <Bag>` gives `v` `<Name>.Value` | Loosening the checker to the example | If Ben wants `m2[c] = m[c]` to copy without a test |
| mod50b's nine questions: `[builder.singular]` exempt; only `pub let` of the root builder is a Program; ParamF64/ParamInt and Site printing refused; `[check.build-only]` superseded | Treating every top-level let as a Program | — |
| rev50-mod2's: a Program let's lambdas are run-time code (no reads/site); `out` only on the state; `min` only on builder fields; an event port is a list of records or unions, any other function-free type a value input; union case names are port names | My earlier reading (unlimited non-record lists only) | — |
| The IR must give bench-eval's traps and counts with top-level lets (constants run as inits under the budget) | Constants as build-time values, uncharged | If Ben rules constants are build time in core Bench too |
| Lowering's depth guard takes its stack budget as a parameter | The absolute 768 KiB | — |
| A builder value is a `Val::Record` with hidden name and site fields (bt50) | A new `Val::Builder` variant | If the hidden fields leak (the review found they don't) |
| Core bodies' pushes charge nothing, to match bench-rt's once-per-call charges | Per-push charging in both engines | `b8GYEY` proposes a `charge` primitive |

## Reviews and tests

- **Reviewed this session:** 4e47687d (rev50-mod), 8bb5e109 (rev50-ir), 0db6f186 (rev50-interp), fdaf77af (rev50-mod2), 47f6b2f4 (rev50-ho), e58ba696 (rev50-bt). The first four's findings are fixed; the last two's are the red probes above. Not reviewed: 44e3081c, b930e96b (review fixes, read in full by the main thread) and 91800ae4 (the fix for a review's gap, read in full).
- **Fast suite:** green on every commit. `npm test` ran 34 s once (over the 30 s budget) with agents running.
- **Prerelease at wrap-up:** passed: JS 68 of 68, Rust 144 test binaries with no failure (`npm run test:prerelease`, on 91800ae4).

## A mistake this session

The main thread ran `git reset --hard` to set aside a staged squash and discarded the job log's uncommitted events (`.jobs/log/*.jsonl` is the record; `.jobs.db` is a cache rebuilt from it). The lost notes and closes were replayed by hand; one issue got a new id (lxCaYF became Fk9BIQ). The trap is in `project/README.md`. Commit `.jobs` with every squash.

## Open

- **From earlier sessions, unchanged:** `7D8NGV`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, `0U1UjY`, `KVRwbA`.
- **Spec questions left by bt50** (on `GXtglV`): `site()` of a record item's field; whether a `[<name union>]` field is names or a union list; `name-type` can't tell `int` from `u8`. A 100-step chain hits the parser's depth cap (E021).
- **The release wasm** gzips to 499,416 bytes (recorded); the 1 MB projection in the page-slice findings stands.
- **Stale worktrees:** the 15 from earlier sessions remain under `.claude/worktrees/`. This session's are removed.
