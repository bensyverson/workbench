# Handoff: session 51 (2026-12-05)

Start with `job orient`, then this doc. It is current only if nothing was committed after the commit that adds it. Ben asked for Sonnet implementers and reviewers, with Opus for design and discovery only. This session ran Sonnet throughout, except par51 (parity, Opus, because it included designing the generator).

**The two engines agree exactly, data files are real, and the modules work is down to 5 pending ids.** bench-eval and the IR interpreter agree on every value (floats to the bit), trap (kind, file, span, function) and count, across the corpus, the three ports and a seeded program sweep (`23f8eb41`, closing 2Dcv8Q). Data files are read at check time and built into constants at build time (`406ee631`, `b1ad6d1d`). Every trial leg's corrected copy checks clean except one that breaks [decide.plain-read]. Each major commit was reviewed. The last review's findings are fixed. Two prerelease failures were found at wrap-up and are filed (Next, item 1).

## Next

1. **Fix the two prerelease failures** (both found at wrap-up, on `2a3c98fd`):
   - `hvr7Qq`: the 5,000-seed parity sweep (`parity_gen a_long_sweep_agrees`) finds 7 differences (seeds 1658, 2897, 3371, 3577, 3795, 5707; small step and cell counts under cut budgets). It passed on `632f6563`; bisect to `2a3c98fd` (hold/settle, the inner-key retest) or `b1ad6d1d`, fix, and add each seed as a fast test.
   - `74VY3l`: `format_probes token_level_comments_hold` fails 52 of 3,473 cases (comments changed, or refused). Likely `625becf7`'s doc trimming and the `///`-on-a-bracket-line rule.
2. **Open issues from this session** (all with notes, most with probes):
   - `mHUa5g`: `Name(text)` of a Program-declared kind still ends in `RunError::Internal` in bench-eval (no checked program may reach Internal).
   - `hIdrAC`: a builder-typed top-level `let` ends IR lowering in an internal error.
   - `pYYPvy`: function results and fields, and a changing call in a `?.` chain, don't lower.
3. **Modules, `AhbIZw`:** 5 ids pending (the four run-time `decide.*` ids for wb-run, and `decide.gpu`, which waits on 4Czla0 to settle its word and subset). Criterion Mhs (the trial legs) is passed. O13 waits on those 5.
4. **The stage 2 dogfood, `UMKJAZ`,** is now reachable: the legs check, data files build. Its note lists two task-text fixes (where a shared type lives; the task libraries never existed, only mod51's stubs under `scripts/bench-lang-trial/checked/`). The trial `sales.bench` copies build but stop on the stub `csv.bench`; the spec gives CSV no meaning, so a real leg needs a CSV library or a ruling.
5. **Unblocked by parity:** `Kc6Hr9` and `4Czla0` (the GPU leaf).

## Waiting on Ben

Nothing blocks. Every spec question this session was answered by the main thread (below); Ben may overrule any. The two to look at first: `[decide.map-default-compound]` (an arguable reading of `[map.default]`) and the name-type check's fallback (a set of types where no Program is known).

## Rulings by the main thread (in the specs, marked session 51)

| Where | Ruling | Passed over |
|---|---|---|
| MODULES.md [settle.site-paths] | `site()` of a record item's field is its own argument, or the item's call when defaulted | the whole item's call |
| [arg.name-union] | a `[<name union>]` field is a list of names; a case's labeled name-union field takes the bare name; in a name-union place the bare name wins over a scope name | a union list by case steps |
| [typed.declaring-field] | a bare name in a Program has its declaring field's type everywhere, before or after the declaring step (a checker pre-pass); loops and `.keys` over a fixed-type field give typed names | a typed accessor; Programs only compare Values |
| [typed.is-a-name] | element-wise only: a `[Col<f64>]` is no `[Col]` | container coercion |
| [settle.param-call] | `param(1, in: 0...2)` as a `Param<f64>` field's argument is a `Param<f64>` | int from the literal |
| [settle.out-path] | may not pass through another `out =`; may end at an optional; a derived field is read only (A072) | — |
| [settle.data-checked], [settle.file-types] | the host serves files and lists globs (an empty match is an empty list); a host with no data files leaves names unchecked; a file's `[String: T]` is a JSON object; an unknown record key in data is refused (the text said ignored; corrected) | pair arrays; ignoring unknown keys |
| [decide.partial-builder] | A074 for a direct read of the step's own builder in functions a chain calls as steps; a read it can't see traps `unset` | refusing every `(B, …) -> B` |
| LANGUAGE.md [decide.trap-names] | modules add `name-type` and `unset` | a closed list of nine |
| [decide.trap-span], [decide.map-default-compound] | from the parity findings: a place's trap is at the place; a compound store's default is the old value and the key is added at the store; an inout argument adds its key when it runs | the IR's old orders |
| [decide.budgets] | the keys one place adds are charged together once the place is walked | per-key charges |
| check.code, port.doc, decide.gpu | kit-shaped (letter + three digits) case names refused; `///` on Time/Rng refused; gpu waits for 4Czla0 | — |

## Decisions made without Ben (code)

| Call | Passed over | When the other would be right |
|---|---|---|
| Name types keyed by the Program whose builder value the running function holds (`enter_program`), falling back to the union of all Programs' types where none is known | carrying the type on each name value (a bench-rt `Val` change) | if a wrong write must never pass across Programs |
| Derived fields kept filled in the stored slot (bench-eval `Rec::refresh`; the IR emits plain Sets) | computing on read | — |
| Core bodies charge through `charge(n)`/`reserve(n)` primitives; a push in a core body charges nothing | per-push charging in both engines | if bench-rt moves to per-push charges |
| bench-ir builds at `opt-level = 3` in dev, as bench-eval does | unoptimized (the parity ports take seconds) | if build time matters more than test time |
| The trial legs' corrected copies live in `scripts/bench-lang-trial/checked/` with signature stubs for the task libraries | beside the originals (the corpus tests walk `legs/`) | — |

## What landed (all on `main`)

| Commit | What |
|---|---|
| `209a41be`, `b6729677` | Spec rulings (above) |
| `9d38aa32` | Build-time review fixes (SAyiir): A074, the `unset` trap, per-Program name types, the site-table leak, record-field sites |
| `675c8de9` | The module trial legs: ten checker gaps, corrected copies, per-leg correction sizes in the trial README |
| `ae8dbc10` | Higher-order lowering review fixes (HNH82j), entry defaults (ETr1HR), `charge` primitives (b8GYEY) |
| `70d6e3c8` | A lowering hang on a recursion through a run-time chosen function value (sk4ESw) |
| `e55c2684` | The typed-name pre-pass, `out <port> = <path>`, port docs, kit-code names, the pub tip; derived fields in bench-eval; f8VexL |
| `23f8eb41` | Parity (2Dcv8Q): exact agree, place spans, ports on both engines, the program generator; findings in `project/2026-12-05-bench-ir-parity-findings.md` |
| `632f6563` | Derived fields in the IR (7mVr6y), inout default order and grouped key charges (vYsBiJ), progen widened |
| `406ee631` | Data files at check time (GXtglV), name types per Program (Xd7CuA), DiskHost and Files serve data |
| `625becf7` | A074 by binding, binary decode refresh, docs round-trip (0VskFB) |
| `e9dce2bb` | **Security:** data-file paths that leave the package were read from disk before the check refused them; the loader now skips them |
| `b1ad6d1d` | File constants built from data (rtzLTf); `.entry` and `Name(text)` of data kinds run |
| `2a3c98fd` | A place walk's keys charged by what it adds (`hold`/`settle` replaces `prepay`), inner defaults retested after the outer store (9fVUHl), data-file numbers bounded (0uVQGw) |
| probes commits | `bb620931`, `8f6ccd7c`, `8e6b130e`, `16b530aa` (each review's probes) |

## Reviews and tests

- **Reviewed this session:** 9d38aa32 and 675c8de9 (rev51-mod), ae8dbc10 (rev51-ir), e55c2684 (rev51b-mod), 23f8eb41 and 70d6e3c8 (rev51b-ir), 632f6563 and 406ee631 (rev51c). Findings fixed or filed. **Not reviewed:** 625becf7 (small, read in full; the prerelease formatter failure points at it), e9dce2bb (the main thread's own fix, three probes red then green), b1ad6d1d (fc51, read in full; worth a review: new bench-check `Checked` fields, bench-eval `files.rs`, a bench-rt reader mode) and 2a3c98fd (fx51b: hold/settle, the inner-key retest, data-number bounds; sent back once for a span bug its report missed).
- **Fast suite:** green on every commit. The Rust run is ~25 s quiet; it reached 37–55 s while agents built in parallel. The JS run went over budget once (51 s) under load. `ask-panel.test.js` failed once as a whole file under load and passed alone (a Trap in `kit/page/host/README.md`).
- **Prerelease at wrap-up (`npm run test:prerelease`, on 2a3c98fd, 2 min 17 s):** JS 68 of 68 passed; Rust failed two targets, `bench-ir --test parity_gen` (`hvr7Qq`) and `bench-syntax --test format_probes` (`74VY3l`); every other Rust binary passed.
- **Rust fast-suite time** reached 42 s on the last commit with no agent running (25 s at mid-session, quiet). Measure it fresh; if it holds over 30 s, the new parity and probe files are the place to look (`deep.rs` is 5.7 s alone).

## Open

- **From earlier sessions, unchanged:** `7D8NGV`, `px0Cfx`, `9fvyzh`, `iv5Apm` items 3 to 7, `RRM33h`, `vYDMiX`, `45JHYc`, `GRb4XQ`, `MtAuiy`, `0U1UjY`, `KVRwbA`.
- **Spec-silent, left:** a 100-step chain hits the parser's E021 depth cap; a non-Program `let` shared by two Programs names itself; hidden site lists can go stale after `.with(list:)`; names declared in a nested builder (the pre-pass runs at depth 1, first-wins: SUSPECTED by rev51b-mod, unprobed).
- **The generator still lacks** lambdas, generics, string `default:` keys and derived fields (only legal on a state record).
- **Stale worktrees:** the 15 from earlier sessions remain under `.claude/worktrees/`.
