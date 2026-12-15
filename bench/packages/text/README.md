# text: simple case mapping and caseless search, in Bench

`use text { lower, upper, fold, foldRanges, equals, contains, startsWith, endsWith, find, findAll, Span }`. A text in, a mapped text or a span out. Written entirely in Bench over three generated tables, so it gives the same answer on every engine. One code point to one code point: no expansion, no contraction, no context.

```
use text { lower, equals, find }

fn greet(name: String) -> String {
  if equals(name, "world") {
    return "Hello, world!"
  }
  let hit = find(lower(name), "o")
  return hit == none ? name : "{name} has an o at {hit.start}"
}
```

`text` is built into the checker, as `csv` is (`crates/bench-check/src/builtin.rs`): `use text` needs no `packages/` folder, in `wb`, in the page and in an artifact. After editing a file here, `wb package hash bench/packages/text` refills the manifest; the checker holds the new text at its next build.

## API

| Name | Does |
|---|---|
| `lower(text) -> String` | every code point lowercased (the simple mapping; below lists where it differs from JavaScript) |
| `upper(text) -> String` | every code point uppercased (the simple mapping) |
| `fold(text) -> String` | every code point to the smallest in its case-equivalence class; for comparison, not display |
| `foldRanges(ranges) -> [[int]]` | code-point ranges `[first, last]` plus the fold of everything in them, so `fold(ch)` is in the result when something caselessly equal to `ch` is in `ranges`; `regex` uses it for classes under `i` |
| `equals(a, b) -> bool` | equal caselessly: the folds are equal |
| `contains(text, needle) -> bool` | `needle` occurs in `text` caselessly; an empty needle is contained |
| `startsWith(text, prefix) -> bool`, `endsWith(text, suffix) -> bool` | the same at an end; an empty prefix or suffix matches every text |
| `find(text, needle) -> Span?` | the leftmost caseless occurrence as `[start, end)` in the text's own code points, or none; an empty needle matches at 0 |
| `findAll(text, needle) -> [Span]` | every caseless occurrence, leftmost first, none overlapping (the next search starts where the last match ended), folding the text once; an empty needle gives one span, `(0, 0)` |
| `Span { start, end }` | the span type |

Spans are in the text's code points, so a span from `find` indexes the original text, not the folded one.

## What the mappings are

`lower` and `upper` map one code point to one code point: V8's simple mapping where the result is a single code point, the code point itself where it is more or nothing. The tables are generated from V8's own mappings (`scripts/text-tables/generate.mjs`, measured against node 26.13.1, V8 14.6.202.34, ICU 79.1, Unicode 18.0 — the version each file was generated against is in its header), so a single-code-point mapping agrees with JavaScript by construction; the generator checks every code point against V8's caseless matcher and checks every encoding decodes back.

Differences from JavaScript, each measured on this package:

- **A mapping to more than one code point leaves the code point alone.** `lower("İ")` is `"İ"`; JavaScript's `toLowerCase` gives `"i"` + U+0307 (two code points). `upper("ß")` is `"ß"`; JavaScript gives `"SS"`. `upper("ﬁ")` is `"ﬁ"`; JavaScript gives `"FI"`. `upper("ﬅ")` is `"ﬅ"`; JavaScript gives `"ST"`.
- **The final sigma is not context-sensitive here.** `lower("ΣΣ")` is `"σσ"`; JavaScript's `toLowerCase` is, and gives `"σς"` (and `"ΑΣ"` gives `"ας"`). `Σ` always maps to `σ`, `ς` stays `ς`.
- **What stays put:** `lower("ſ")` is `"ſ"` (its simple mapping is itself) while `upper("ſ")` is `"S"`; `upper("K")` (U+212A KELVIN SIGN) is `"K"`.

## What the fold is

`fold` maps every code point to the smallest code point in its case-equivalence class, the classes being V8's caseless (`iu`) matcher's: the generator proposes classes from the case mappings, narrows them with V8's own matcher and checks every code point. Two texts are equal under the caseless calls exactly when their folds are equal, so what counts as equal is decided in one place. The fold's output is for comparison, not display.

- `fold("σ")`, `fold("ς")` and `fold("Σ")` are all `"Σ"` (U+03A3 is the smallest of the class).
- `fold("ß")` and `fold("ẞ")` are `"ß"`.
- `fold("ſ")` and `fold("s")` are `"S"`.
- `fold("İ")` is `"İ"` and `fold("ı")` is `"ı"`: V8's matcher does not equate either with `i` or `I`, so neither does the fold.
- `fold("𝐀")` is `"𝐀"`: a mathematical letter is not caseless-equal to `A` in V8.
- The invariant `fold(lower(x)) == fold(x)` and `fold(upper(x)) == fold(x)` holds for every code point except U+0131 (`ı`): `upper("ı")` is `"I"` in the simple mapping, but `I` is not in `ı`'s class.

## What is absent

No regex, no normalization (NFC and friends), no grapheme clustering, no display width, no sorting or collation, no full or locale case mapping: the mappings are the simple ones, code point by code point. A search is a span search over code points, not a pattern language.

## The tables, and what an import costs

The three table files are generated — never edit them by hand; `node scripts/text-tables/generate.mjs --check` says whether they are current, and the plain run regenerates them. Each holds one `pub let` of maximal constant-delta runs `[from, delta, len]`, sorted by `from`, looked up by binary search:

| Table | Source | Runs | Case-active code points |
|---|---|---|---|
| `lower-table.bench` | 12,191 B | 696 | 1,219 |
| `upper-table.bench` | 12,903 B | 707 | 1,290 |
| `fold-table.bench` | 13,438 B | 725 | 1,344 |

(the counts are from the generator's own report; together 38,532 B of source, 3,021 code points in all).

A table is data, not code, and it is not rebuilt per run: the constants image holds it, C emits it as a static byte array that `bench_begin` copies into the run's memory once, and the wasm engine computes initializers once per module per budget. Reading it costs 0 steps and 0 cells beyond the lookup itself; `--steps 1` does not trap on a program whose only work is a constant's initializer. The tables are not part of a Program's state.

What an import costs, measured 2026-12-14 on a minimal Program (`record State { out: String }`, `init` returning a `String`) with a debug build of `wb`:

| The Program | constants image | `<name>.c` | wasm module |
|---|---|---|---|
| no import | 17 B | 228,493 B | 1,983 B |
| `use text { lower }`, never called | 17 B | 228,497 B | 1,983 B |
| calls `lower` | 25,116 B | 310,549 B | 6,555 B |
| calls `upper` | 25,516 B | 315,925 B | — |
| calls `fold` | 26,156 B | 317,901 B | — |
| calls all three | 76,696 B | 443,460 B | 7,361 B |

An unused import costs nothing: the checker prunes it, and the image and module are identical to no import. Only the functions a Program calls pull their table in. Reproduce with:

```sh
wb export c <file.bench> --program cfg --out <dir>          # then read bench_data[...] and wc -c cfg.c
cargo run -p bench-wasm --example module_size -- <file.bench> init   # image and module bytes
```

The page core is the one place the whole kit pays: the table texts are embedded in the checker (`include_str!`), so every page carries them whether it uses `text` or not — +43,852 B raw, +7,655 B gzipped (wasm-dev profile, `cargo build -p wb-wasm --target wasm32-unknown-unknown --profile wasm-dev`, then `gzip -9 -c <wasm> | wc -c`; the without-text number is the same build of the tree before the package).

## Cost

A mapping costs about 13 steps a code point that hits a run, 11 that does not (measured on 64/128/256-code-point ASCII strings, tree engine: `wb bench run <file> main --engine tree --stats`). The default 10,000,000-step budget maps about 750,000 characters in one call. `find`, `findAll`, `contains`, `startsWith` and `endsWith` fold the text into a list of code points first, and ASCII folds without the table: a search costs about 2 steps a code point of an ASCII text (1,000,000 code points: 2,000,025 steps, 3,000,040 cells, the default budget being 10,000,000 of each) and about 12 for a code point the table maps (500,000 Greek code points, 1 MB: 6,050,025 steps). Both by `scripts/text-dogfood/measure.sh target/release/wb`; the first is held to half the step budget by `crates/wb-cli/tests/it/text_package.rs`. A loop of `find` over the rest of a text folds the rest each time: use `findAll` for every match.

## Tests

[`bench/tests/text/tests.bench`](../../tests/text/tests.bench) has the checks: the extremes (empty needle, empty text, astral characters, the Kelvin sign, long s, `İ`, `ß`, the final sigma), a golden sample of 275 case-active code points, and a sweep of every code point. `crates/wb-cli/tests/it/text_package.rs` runs each check on the tree walker, the IR, the LIR, wasm and C, and wants every list empty and the sweep's number equal on all five.

## Traps

- **Editing a table file by hand and `generate.mjs --check` then fails** → the tables are generated; change the generator or the Unicode data behind it, never the file. (confirmed 2026-12-14)
- **`use "text.bench"` from a file outside the package says the export is not visible** → test through `use text { ... }` (a program under `bench/` finds `packages/text` above it); only `export` names are visible that way.
