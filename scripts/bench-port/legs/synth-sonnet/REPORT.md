# Synth port: report

## Difficulty

**3 of 5.** Most of the synth went across almost line for line, and every compared input matched the original. The cost was in three places: an optional list result that the declared signatures of `order` and `orderedOps` need and the tier cannot give; type errors that appeared only for some callers of a helper, or only with one spelling of a null check; and a renderer that had to be rebuilt around flat per-voice lists, which then runs out of its step budget on a real-size render.

## What I built

`bench/`: `pitch.js`, `env.js`, `graph.js`, `patch.js`, `synth.js`, `render.js`, `wav.js` (about 490 lines), plus `proposals.js`.

19 entries. **13 pass under their declared signature, 6 more pass only under a proposed one** (4 that had none, and `order` and `orderedOps`). The passing entries also lower together as one program.

| Entry | Passes | Tier |
|---|---|---|
| noteHz, opHz, makeEnv, lengthOf, noteName, containerBits | declared | Bench |
| shape, schedule, renderPatch, renderAll, patchOfState, encodeWav, base64 | declared | CPU |
| release, stepEnv | proposed (open) | Bench |
| patchOfRecord, exportWav | proposed (open) | CPU |
| order, orderedOps | proposed only; declared is refused (L003) | CPU |

Where an entry is CPU tier, the usual reason is that it makes a list whose length is known only at run time. `schedule`, `patchOfState` and `patchOfRecord` are plain maps over bounded lists, and are CPU tier only because Bench has no way to write a map.

**Speed of the emitted JavaScript** (from one full timed run; ratio to the original):

| Entry | Ratio | Note |
|---|---|---|
| scalar entries | about 1.0 to 1.2x | |
| schedule, order, orderedOps | 1.7 to 1.8x | |
| renderPatch | 2.7x (53 ms vs 20 ms, 3.5 s of sound) | the middle half of samples spread 50%, so treat it as rough |
| renderAll / exportWav | 1.5x / 1.4x | same preset; this disagrees with 2.7x for the renderer inside them, another sign of noise |
| shape | 6.0x (100,000 points) | likely the new envelope record per `release`/`advance`; not measured separately |
| stepEnv | 3.8x | returns two records where the original mutates one |
| encodeWav | 2.5x; 47 ms vs 3 to 4 ms (about 14x) at the longest size | pushes one byte at a time into a growable list, where the original fills a `Uint8Array` |
| base64 | 0.95x | |
| patchOfState / patchOfRecord | 0.2x / 0.5x | faster; no object spread copies |

**Budget findings at real size.** `renderPatch`, `renderAll` and `exportWav` on the pad preset at 44,100 Hz trap with N015-style `steps`: the 10,000,000-step budget runs out in `renderPatch`'s per-operator loop (`bench/synth.js:162` or `:173`) with about 198,000 samples made. That is about 50 steps per sample, so roughly 4.5 s of sound. The original does the whole phrase in about 110 to 130 ms. So the CPU tier cannot render this synth's ordinary presets, and the longest allowed render (1,920,000 samples) is far further out. `encodeWav` at its longest (20 s, 96 kHz, 24-bit) fits, but uses 5.76 M of the 10 M list items; `base64` of 20 s at 16 bits uses 4.7 M. I did not work around the budgets.

## What I guessed

- **Number to text.** `noteName` uses `"" + number` and `letter + number`. `docs/kit/docs/lambdas.md` ("What a string can do") lists `<s> + <t>` for strings and says nothing about numbers. It lowers in Bench and matched on 100 of 100 inputs. My first try was an invented `numberText` (L001).
- **Defaults on reads that cannot miss.** Many `?? 0` / `?? ""` defaults in `synth.js`, `graph.js` and `wav.js` are there only because an index read is possibly empty. I assumed they are never taken for the data the task describes.
- **`patchOfState` / `patchOfRecord`:** an operator naming no envelope is dropped (the original gives it an empty one). The signature note says this cannot happen for state; I assumed the same for records.
- **`renderPatch`:** a cable from an unknown operator cannot reach the renderer, because `order` then reports a cycle. I did not reproduce JavaScript's `outs[undefined]`.
- **`pop`, `[i] = v`** on locals, from API.md's CPU tier bullet. There is no `shift`, `splice` or `sort`, so I wrote them by hand.
- **An empty typed list.** I wrote `const live = [0]; live.pop();`, so the type is fixed at the declaration. lambdas.md says a bare `[]` is typed by its first push anywhere, which probably would have worked; I did not try it.
- **Bit operations.** I assumed `>>>`, `>>` and `&` follow JavaScript's ToInt32/ToUint32 rules, to stand in for `DataView`. The `encodeWav` comparisons agree.

## Where the docs or rules misled me

1. **Kit bug (V002).** A `let` taken from an enum field and reassigned a literal widens to `str`; used through a helper whose result feeds back into a `let` from `makeEnv`, lowering produces a Kernel the verifier refuses. Repro: in `env.js`, `advance(e) { let stage = e.stage; if (e.level >= 1) stage = "decay"; return { …, stage: stage, … }; }` with `shape` doing `let e = makeEnv(spec, rate); … e = release(e); e = advance(e);`. Output: `V002 shape: Field 'stage' is str, not "attack"|"release".` For `stepEnv` the same code gives an ordinary L003 (`stage: str`). `lower/README.md` says a declared enum is never widened by a literal, yet here the field became `str`. Workaround: no `let`; a `done` flag and `stage: done ? "decay" : e.stage`.
2. **`=== null` did not narrow; `== null` did.** After `if (ops === null) { …; return …; }`, `ops` (an optional growable list) was still possibly empty (L008 and L003 on every later use). Changing only `===` to `==` fixed it (checked again by reverting: refused). API.md and START.md write `== null` / `!= null`, and the tip says `if (ops != null)`, but neither says `===` differs. lambdas.md calls `==` advice-only. `lower/README.md` lists `!== null` among checks. In another run (while a callee was missing) the kit also said `'==' between unknown and null can coerce. Use '===' instead`, the opposite advice.
3. **Optional growable results.** `lambdas.md` says a growable list returned where a bounded list is declared is accepted, and names only "a list's items" as the place it does not cross. It is also refused through an optional and a union. `lower/README.md` (The CPU tier) does say so, but START.md does not send an author there. The message's fix, "Give it a [str; 16]? value", names a type an author has no way to make.
4. **A helper's types depend on who calls it.** `order`'s `edge[1] ?? ""` is required under `order`'s signature (`list(list("str", 2))`). Under `orderedOps`, which wrote pairs as `[m.from, m.to]`, the same line is L003 "never empty". The error points into `graph.js`; the cause is the literal in `patch.js`, which the message does not name.
5. **L001's fix text is false here:** "a top-level helper or constant is not visible, so pass it in or declare it". Top-level helpers and constants are visible; the name just did not exist.
6. **L012's fix text** suggests `w.board, w.pool(name)`, which belong to some other Dialect. (I saw it on a run where a missing import left a helper unreached by the CPU slot.)
7. **Budget numbers** are not on the pages START.md points to for the tier (API.md says "run-time budgets"). The checker output gave me the 10,000,000.
8. The checker's note for passing CPU entries, "It makes this helper CPU-only, and no tier: "cpu" slot calls it, so it runs Bench", reads like a failure on an entry that passed. It is describing the Bench attempt.

## What could not be expressed

- **`opt(list)` result built at run time** (`order`, `orderedOps`). I tried returning the grown list, `[...out]`, an early `return null`, and passing it through a record field: all L003. Smallest change: let the capacity `cap` cross an optional (`growable?` into `list(t, n)?`).
- **A map over a list in Bench.** `notes.map(…)` is L002 / L005 ("loop with for … of"), and a loop cannot build a list in Bench. Smallest change: a `map` whose result keeps the source list's max. This alone would likely put `schedule`, `patchOfState` and `patchOfRecord` in Bench.
- **Changing a record in place.** `copy.note = 1` on a local record is L013 ("read-only at run time"). So the renderer cannot hold a voice as a record it updates; and `release`/`stepEnv` cannot keep their original shape. Smallest change: field stores on records the lambda made, in the CPU tier.
- **`shift`, `splice`, `sort`, `findIndex`, `includes`:** none documented; all written as loops (I probed only `map`).
- **A byte array / typed array.** `Uint8Array` and `Float64Array` are growable `f64` lists, one counted item each.
- **Rendering at real size** within the step budget (see above). Smallest change: a budget the slot can declare or that scales with a declared output size (`frames`).

## What I bent

| What | How | Cost |
|---|---|---|
| `release`, `stepEnv` (proposed) | return a new envelope; `stepEnv` returns `{ level, env }`. Adapters pass the result through | 2.6x to 3.8x on `stepEnv` in the first runs; callers must reassign |
| `order` (proposed, `orderResult`) | returns `{ cyclic, names }`; the adapter gives `cyclic ? null : names` | an extra function and a `sortedNames` split. The cycle test is computed in Bench; the adapter only picks the shape |
| `orderedOps` (proposed, `orderedOpsResult`) | same, `{ cyclic, ops }` | an extra function |
| `patchOfRecord`, `exportWav` (proposed) | seven parameters; keyed objects become lists of named records, triples become structs. Adapters only reshape | long signatures |
| edge pairs | `const pair = [m.from]; pair.push(m.to);` so `order`'s reads type the same under both callers (item 4) | an odd-looking line with a comment, and the edge lists become CPU-tier lists |
| `== null` | instead of `=== null` (item 2) | none, but easy to "tidy" back into a failure |
| envelope stepping | a scalar helper `rawLevel` shared by `advance` and the renderer; stages are numbers 0/1/2 in the renderer | the attack ceiling is written twice |
| voices | a list of live slots, a free list, and flat per-slot-and-operator lists (`level`, `stage`, `turns`, `step`, `prev`, `amp`) instead of voice objects; hand-written shift and splice | the largest change: `renderPatch` is about 170 lines against about 70, and much less readable |
| cables | `feedStart` / `feedFrom` / `feedAmount` in place of per-operator lists of pairs | indirection; seed-then-`pop` lines to type the lists |
| sort | insertion sort in `timelineOf` | about 15 lines |
| queue in `order` | a head index over the output list instead of `shift`; in-degrees in a list found by name, not an object keyed by name | a linear name lookup |
| spreads | records rebuilt field by field (`renderAll`, `patchOfState`) | verbose; a new field would be silently left out |
| `DataView`, `charCodeAt`, `B64[i]` | `pushInt` with shifts; `utf16Codes()` and `fromUtf16Codes` | `encodeWav` and `base64` are CPU tier |
| `reduce`, `every`, `find`, `includes` | loops | minor |

## Checker runs

17 runs are logged in `log.jsonl` before the final confirmation run. Runs 13 to 17 were probes of claims in this report, on temporary edits that I restored from a copy.

| Run | Entries | First problem |
|---|---|---|
| 1 | 7 | `shape` V002; `noteName` L001 (`numberText`) |
| 2 | 3 | none refused (`stepEnv`, `shape`, `noteName` pass after fixes; probe line added to `pitch.js`, then removed) |
| 3 | all | `order`, `orderedOps` L003 growable into `[…; 16]?`; `renderPatch` L008; 11 of 15 declared pass |
| 4 | 10 | same as run 3 |
| 5 | `order` | `[...out]`: still L003 |
| 6 | `order` | early `return null`: still L003 |
| 7 | `order` | returning only `out`: still L003 against the optional |
| 8 | 3 | first `orderResult`: union of a bounded and a growable field, L003 |
| 9 | 3 | after `== null`: `renderPatch` passes; `order`, `orderedOps` still L003 |
| 10 | 5 | BP105: my edit script had not written `order` into `graph.js` |
| 11 | all | only the declared `order` / `orderedOps` L003; all proposals pass |
| 12 | all, timed | the same, plus the real-size step traps |
| 13 | `renderPatch` | probe: `=== null`, L008 |
| 14 | `schedule` | probe: `.map`, L002 |
| 15 | `schedule` | probe: field assignment, L013 |
| 16 | 2 | probe: V002 repro (`shape`), L003 (`stepEnv`) |
| 17 | `order` | probe: result through a record field, L003 |
| 18 | all, untimed | final confirmation: only the declared `order` / `orderedOps` L003; 13 of 15 declared pass, 2 more and the 4 open entries pass under proposals |

I read `lower/README.md` only after run 17, to check what the report says about the docs.
